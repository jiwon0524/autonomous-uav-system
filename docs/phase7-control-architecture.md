## Phase 7-2 업데이트

가상 이륙·HOLD·착륙과 방향 기반 수동 입력 모델을 추가했다. 실제 물리나 송신이 아니며 지상/공중 ARM 조건과 권한 중립화를 적용한다. 테스트 및 제한은 `phase7-step2-validation.md` 참조.

# Phase 7-1 백엔드 명령 통합 — 진행 중

개발 simulation/debug에서만 컴파일되는 Rust `flight_command` 관리자를 기존 `virtual_control` 런타임에 포함했다. 기존 runtime mutex 안에서 세션·포커스·안전·기록 상태와 입력 만료를 검사한 후 명령 상태를 변경한다. 별도 IPC/ACL은 추가하지 않고 개발 전용 `virtual_input`에 선택적 요청을 전달한다. release에는 해당 핸들러가 없다. 실제 통신 어댑터는 없다.

가상 ARM/DISARM/MODE는 메모리 모델만 변경한다. 검증→대기→ACK 후 별도 주기에서 가상 모델을 변경하고 다음 주기에서 완료를 표시한다. TAKEOFF/HOLD/LAND/RETURN/MANUAL은 REJECTED다. 전환마다 기존 유한 비동기 큐에 세션·명령 ID·종류·상태·사유를 기록한다. 종료와 watchdog 권한 회수 시 대기 명령을 취소한다. 큐 쓰기는 try_send로 디스크 I/O를 mutex 안에 수행하지 않는다. 큐 접수는 디스크 영속화 확인이 아니다.

기존 임대와 watchdog을 재사용하지만 새 명령 경합·오류 주입 시험 전부가 통과한 것은 아니다. 모델 상태는 PX4 관찰이 아니다. 실제 어댑터 및 권한 활성화는 별도 설계와 검증 전 금지한다.
