//! Webull API Client
//!
//! Implements Webull's authentication and trading API endpoints.

use crate::http::{execute, HttpMethod, HttpRequest};
use chrono::Utc;
use models::order::{Order, OrderRequest, OrderSide, OrderStatus, OrderType};
use models::portfolio::{AccountBalance, AccountSummary, Position};
use serde::Deserialize;
use std::collections::HashMap;

const USER_API_URL: &str = "https://userapi.webull.com/api";
const TRADE_API_URL: &str = "https://tradeapi.webull.com/api/trade";
const QUOTE_API_URL: &str = "https://quoteapi.webull.com/api";

pub struct WebullClient {
    device_id: String,
    access_token: String,
    trade_token: Option<String>,
    account_id: Option<String>,
}

impl WebullClient {
    pub fn new(
        device_id: String,
        access_token: String,
        trade_token: Option<String>,
        account_id: Option<String>,
    ) -> Self {
        Self {
            device_id,
            access_token,
            trade_token,
            account_id,
        }
    }

    fn default_headers(&self) -> HashMap<String, String> {
        let mut headers = HashMap::new();
        headers.insert("Accept".to_string(), "application/json".to_string());
        headers.insert("Content-Type".to_string(), "application/json".to_string());
        headers.insert("did".to_string(), self.device_id.clone());
        headers.insert("access_token".to_string(), self.access_token.clone());
        headers.insert("platform".to_string(), "web".to_string());
        headers.insert("os".to_string(), "web".to_string());
        headers.insert("osv".to_string(), "Mozilla/5.0".to_string());
        headers.insert("app".to_string(), "global".to_string());
        headers.insert("appid".to_string(), "webull-webapp".to_string());
        headers.insert("ver".to_string(), "3.39.18".to_string());
        headers.insert("lzone".to_string(), "dc_core_r001".to_string());
        headers
    }

    fn api_get<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T, String> {
        let response = execute(HttpRequest {
            method: HttpMethod::Get,
            url: url.to_string(),
            headers: self.default_headers(),
            body: None,
            timeout_ms: 30000,
        });

        if !response.is_success() {
            return Err(format!(
                "API error {}: {}",
                response.status,
                response.error.unwrap_or(response.body)
            ));
        }

        response.json::<T>()
    }

    fn api_post<T: serde::de::DeserializeOwned, B: serde::Serialize>(
        &self,
        url: &str,
        body: &B,
    ) -> Result<T, String> {
        let mut headers = self.default_headers();

        if let Some(ref token) = self.trade_token {
            headers.insert("t_token".to_string(), token.clone());
        }

        let body_str = serde_json::to_string(body).map_err(|e| e.to_string())?;

        let response = execute(HttpRequest {
            method: HttpMethod::Post,
            url: url.to_string(),
            headers,
            body: Some(body_str),
            timeout_ms: 30000,
        });

        if !response.is_success() {
            return Err(format!(
                "API error {}: {}",
                response.status,
                response.error.unwrap_or(response.body)
            ));
        }

        response.json::<T>()
    }

    /// List all accounts
    pub fn list_accounts(&self) -> Result<Vec<AccountSummary>, String> {
        #[derive(Deserialize)]
        struct AccountListItem {
            #[serde(rename = "secAccountId")]
            sec_account_id: i64,
            #[serde(rename = "brokerAccountId")]
            broker_account_id: Option<String>,
            currency: Option<String>,
        }

        let url = format!("{}/account/getSecAccountList/v5", USER_API_URL);
        let accounts: Vec<AccountListItem> = self.api_get(&url)?;

        let mut result = Vec::new();

        for acct in accounts {
            let account_id = acct.sec_account_id.to_string();

            let (balance, positions) = match self.get_account_details(&account_id) {
                Ok((b, p)) => (b, p),
                Err(_) => (
                    AccountBalance {
                        currency: acct.currency.clone().unwrap_or_else(|| "USD".to_string()),
                        total_equity: 0.0,
                        available_cash: 0.0,
                        buying_power: 0.0,
                        locked_cash: 0.0,
                    },
                    vec![],
                ),
            };

            result.push(AccountSummary {
                id: account_id,
                name: format!("Webull Account {}", acct.sec_account_id),
                broker_id: "broker-webull".to_string(),
                is_paper: false,
                balance,
                positions,
                updated_at: Utc::now(),
                extensions: acct.broker_account_id.map(|id| {
                    let mut map = HashMap::new();
                    map.insert(
                        "broker_account_id".to_string(),
                        serde_json::Value::String(id),
                    );
                    map
                }),
            });
        }

        Ok(result)
    }

    fn get_account_details(
        &self,
        account_id: &str,
    ) -> Result<(AccountBalance, Vec<Position>), String> {
        #[derive(Deserialize)]
        struct AccountDetails {
            #[serde(rename = "netLiquidation")]
            net_liquidation: Option<String>,
            #[serde(rename = "totalCash")]
            total_cash: Option<String>,
            #[serde(rename = "dayBuyingPower")]
            day_buying_power: Option<String>,
            currency: Option<String>,
            positions: Option<Vec<WebullPosition>>,
        }

        #[derive(Deserialize)]
        struct WebullPosition {
            ticker: Option<TickerInfo>,
            position: Option<String>,
            #[serde(rename = "costPrice")]
            cost_price: Option<String>,
            #[serde(rename = "lastPrice")]
            last_price: Option<String>,
            #[serde(rename = "marketValue")]
            market_value: Option<String>,
            #[serde(rename = "unrealizedProfitLoss")]
            unrealized_pnl: Option<String>,
            #[serde(rename = "unrealizedProfitLossRate")]
            unrealized_pnl_rate: Option<String>,
        }

        #[derive(Deserialize)]
        struct TickerInfo {
            symbol: Option<String>,
        }

        let url = format!("{}/v2/home/{}?withPosition=true", TRADE_API_URL, account_id);
        let details: AccountDetails = self.api_get(&url)?;

        let parse_amount =
            |s: Option<String>| -> f64 { s.and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0) };

        let balance = AccountBalance {
            currency: details.currency.unwrap_or_else(|| "USD".to_string()),
            total_equity: parse_amount(details.net_liquidation),
            available_cash: parse_amount(details.total_cash),
            buying_power: parse_amount(details.day_buying_power),
            locked_cash: 0.0,
        };

        let positions = details
            .positions
            .unwrap_or_default()
            .into_iter()
            .filter_map(|p| {
                let symbol = p.ticker?.symbol?;
                let quantity = p.position?.parse::<f64>().ok()?;

                Some(Position {
                    symbol_id: symbol,
                    quantity,
                    average_price: parse_amount(p.cost_price),
                    current_price: parse_amount(p.last_price),
                    unrealized_pnl: parse_amount(p.unrealized_pnl),
                    unrealized_pnl_percent: parse_amount(p.unrealized_pnl_rate),
                })
            })
            .collect();

        Ok((balance, positions))
    }

    /// Get positions for an account
    pub fn get_positions(&self, account_id: &str) -> Result<Vec<Position>, String> {
        let (_, positions) = self.get_account_details(account_id)?;
        Ok(positions)
    }

    /// Submit an order
    pub fn submit_order(&self, account_id: &str, order: &OrderRequest) -> Result<Order, String> {
        // First, get the ticker ID for the symbol
        let ticker_id = self.get_ticker_id(&order.symbol_id)?;

        #[derive(serde::Serialize)]
        struct PlaceOrderRequest {
            #[serde(rename = "secAccountId")]
            sec_account_id: String,
            #[serde(rename = "tickerId")]
            ticker_id: i64,
            action: String,
            #[serde(rename = "orderType")]
            order_type: String,
            #[serde(rename = "timeInForce")]
            time_in_force: String,
            #[serde(rename = "lmtPrice")]
            #[serde(skip_serializing_if = "Option::is_none")]
            limit_price: Option<f64>,
            #[serde(rename = "auxPrice")]
            #[serde(skip_serializing_if = "Option::is_none")]
            stop_price: Option<f64>,
            #[serde(rename = "outsideRegularTradingHour")]
            outside_rth: bool,
            qty: f64,
        }

        let action = match order.side {
            OrderSide::Buy => "BUY",
            OrderSide::Sell => "SELL",
        };

        let order_type_str = match order.order_type {
            OrderType::Market => "MKT",
            OrderType::Limit => "LMT",
            OrderType::Stop => "STP",
            OrderType::StopLimit => "STP_LMT",
        };

        let req = PlaceOrderRequest {
            sec_account_id: account_id.to_string(),
            ticker_id,
            action: action.to_string(),
            order_type: order_type_str.to_string(),
            time_in_force: "DAY".to_string(),
            limit_price: order.limit_price,
            stop_price: order.stop_price,
            outside_rth: false,
            qty: order.quantity,
        };

        // Check if trade token is available
        if self.trade_token.is_none() {
            return Err("Trade PIN not verified. Please unlock trading first.".to_string());
        }

        #[derive(Deserialize)]
        struct PlaceOrderResponse {
            success: Option<bool>,
            #[serde(rename = "orderId")]
            order_id: Option<i64>,
            msg: Option<String>,
        }

        let url = format!("{}/v2/order/{}/place", TRADE_API_URL, account_id);
        let resp: PlaceOrderResponse = self.api_post(&url, &req)?;

        let success = resp.success.unwrap_or(false);
        if !success {
            return Err(resp
                .msg
                .unwrap_or_else(|| "Order placement failed".to_string()));
        }

        let order_id = resp
            .order_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| format!("WB{:016x}", rand::random::<u64>()));

        Ok(Order {
            id: order_id.clone(),
            request: order.clone(),
            status: OrderStatus::Submitted,
            created_at: Utc::now(),
            updated_at: Utc::now(),
            filled_quantity: 0.0,
            average_filled_price: None,
            extensions: Some({
                let mut map = HashMap::new();
                map.insert(
                    "ticker_id".to_string(),
                    serde_json::Value::Number(ticker_id.into()),
                );
                map
            }),
            persona_id: order.persona_id.clone(),
        })
    }

    /// Get ticker ID from symbol
    fn get_ticker_id(&self, symbol: &str) -> Result<i64, String> {
        #[derive(Deserialize)]
        struct SearchResult {
            #[serde(rename = "tickerId")]
            ticker_id: i64,
            symbol: String,
        }

        let url = format!(
            "{}/search/pc/tickers?keyword={}&pageIndex=1&pageSize=5",
            QUOTE_API_URL, symbol
        );

        let results: Vec<SearchResult> = self.api_get(&url)?;

        results
            .into_iter()
            .find(|r| r.symbol.eq_ignore_ascii_case(symbol))
            .map(|r| r.ticker_id)
            .ok_or_else(|| format!("Symbol not found: {}", symbol))
    }
}
