# 개발용 가상 명령 상태

Rust `flight_command`가 세션별 ID, 요청 시간, 명령, 권한·안전 결과, 상태·사유와 가상 ARM/모드를 보유한다. REQUESTED→VALIDATING→PENDING→ACKNOWLEDGED 후 가상 상태 적용 및 다음 주기 관찰을 거쳐 COMPLETED다. 지원하지 않는 동작은 REJECTED이고 5초 만료는 TIMEOUT이다. 같은 세션의 중복 ID·진행 중 중복 및 구 세션 전환을 거부한다. 권한 회수 시 대기 명령은 CANCELLED다. 기본 LOCKED는 명령이 없을 때 UI에 표시한다.

실제 FC ACK나 관찰이 아니며, 새 명령 경로의 모든 타임아웃·오류 경합이 Tauri 종단 간으로 검증된 것은 아니다.
