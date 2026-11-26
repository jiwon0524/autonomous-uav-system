# 제어 권한

권한 표현은 OFFLINE, READ_ONLY, SIMULATION, CONTROL_LOCKED, CONTROL_READY, CONTROL_ACTIVE, FAILSAFE를 구분한다. 새 모델은 SIMULATION 상태 및 일치하는 티켓에서만 동작하며 CONTROL_READY/ACTIVE의 실제 기체 활성화 경로가 없다. 기존 백엔드 가상 세션이 실제 연결 및 재생과 상호배제하고 watchdog과 기록 오류에 대응한다. 새 UI 상태는 백엔드 보안 경계가 아니며 안전 이벤트와 원자적으로 연결된 별도 명령 권한 관리자는 아직 없다. 포커스 상실·세션 종료 시 UI는 취소한다. 자동 재승인하지 않는다.
