# broker-webull

Webull OpenAPI 연동 플러그인 for KL Investment.

## 개요

Webull API를 통해 미국 주식, ETF, 옵션, 암호화폐 거래를 지원하는 WASM 플러그인입니다.

### 지원 자산

| 자산군 | 구현 상태 | 설명 |
|--------|----------|------|
| 미국 주식 | ✅ 완료 | NYSE, NASDAQ, AMEX |
| ETF | ✅ 완료 | 모든 미국 상장 ETF |
| 옵션 | 🚧 계획 | 향후 지원 예정 |
| 암호화폐 | 🚧 계획 | 향후 지원 예정 |

### 플러그인 인터페이스

| 함수 | 연동 API | 상태 |
|------|----------|------|
| `initialize()` | Device ID + Token 인증 | ✅ |
| `get_accounts()` | /account/getSecAccountList | ✅ |
| `get_positions()` | /v2/home/{id}?withPosition=true | ✅ |
| `submit_order()` | /v2/order/{id}/place | ✅ |

## Persona 연동

KL Investment v0.8.9부터 **Persona(가상 서브계좌)** 기능을 지원합니다.

```json
// RPC: personas.create
{
  "name": "Webull Growth Portfolio",
  "broker_id": "broker-webull",
  "broker_account_id": "your-sec-account-id",
  "budget": 25000
}
```

## 설정

### 1. Webull 계정 준비

1. Webull 앱 또는 웹에서 계정 생성
2. 거래 PIN 설정 완료

### 2. 브로커 초기화

```json
// RPC: plugins.initializeBroker
{
  "plugin_id": "broker-webull",
  "credentials": {
    "device_id": "generated-device-id",
    "access_token": "your-access-token",
    "trade_token": "your-trade-token"
  }
}
```

### 3. 인증 흐름

Webull은 Device ID 기반 인증을 사용합니다:
1. Device ID 생성 (앱 고유 식별자)
2. 이메일/전화번호 + 비밀번호로 로그인 → Access Token
3. Trade PIN 입력 → Trade Token (주문에 필요)

### 4. 빌드

```bash
# WASM 타겟 추가 (최초 1회)
rustup target add wasm32-wasip1

# 빌드
cargo build --target wasm32-wasip1 --release

# 결과물: target/wasm32-wasip1/release/broker_webull.wasm
```

## 아키텍처

```
broker-webull/
├── src/
│   ├── lib.rs          # WASM 진입점, 플러그인 인터페이스
│   ├── http.rs         # HTTP 호스트 함수 래퍼
│   └── webull.rs       # Webull API 클라이언트
├── manifest.json       # 플러그인 매니페스트
├── Cargo.toml
└── README.md
```

## API 환경

| API | Base URL |
|-----|----------|
| User API | `https://userapi.webull.com/api` |
| Trade API | `https://tradeapi.webull.com/api/trade` |
| Quote API | `https://quoteapi.webull.com/api` |

## 데이터 매핑

### 잔고 조회 (get_accounts)

```
Webull API                     → Plugin API
────────────────────────────────────────────────
netLiquidation                 → AccountBalance.total_equity
totalCash                      → AccountBalance.available_cash
dayBuyingPower                 → AccountBalance.buying_power
```

### 주문 (submit_order)

```
Plugin API                     → Webull API
────────────────────────────────────────────────
OrderType::Market              → orderType = "MKT"
OrderType::Limit               → orderType = "LMT"
OrderType::Stop                → orderType = "STP"
OrderSide::Buy                 → action = "BUY"
OrderSide::Sell                → action = "SELL"
```

## 제한사항

1. **Trade PIN 필수**: 주문 제출에는 Trade Token이 필요 (Trade PIN 인증 후 획득)
2. **허용된 호스트만**: `userapi.webull.com`, `tradeapi.webull.com`, `quoteapi.webull.com`만 접근 가능
3. **비공식 API**: Webull API는 공식 문서가 제한적이며, 변경될 수 있음

## 참고 자료

- [Webull](https://www.webull.com)
- [KL Investment 메인 프로젝트](https://github.com/kpopdotlink/klinvestment)
