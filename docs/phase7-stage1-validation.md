# Phase 7-1 중간 검증

기준 bfee305: Windows 직렬 수정 및 공개 main 팀원 파일 포함. 원본 개발 이력과 미커밋 문서는 원본 worktree에 유지. 제품 명령 전송 및 IPC 추가 없음. 새 모델 단위 시험은 실제·오프라인 거부, 구 티켓, 중복, ACK/관찰 구분, 타임아웃, 취소, 거부 및 실패를 검사한다. TypeScript, 전체 프런트엔드 시험과 Vite 빌드 PASS. Rust 기본 60·simulation 77 및 각 Tauri 권한 시험 PASS. 실제 개발 Tauri의 기존 가상 제어 GUI 회귀 PASS(다섯 모의 안전 잠금 및 watchdog 0.445초); 새 명령 패널의 REQUESTED→VALIDATING→PENDING→ACKNOWLEDGED→COMPLETED를 실제 Tauri 웹뷰에서 검증했고 별도 관찰 단계를 확인했다. 전체 GUI 재실행 42/42 PASS(9개 메뉴, Dark/Day, 오프라인 입력, 안전·기록/재생 포함). 첫 실행은 fixture 실행 파일 경로 누락으로 중단했으며 별도로 보존한다. 일반 release 및 simulation feature release에서 읽기 IPC 양성 대조와 가상 IPC 8개 미등록 PASS.

PX4 checkout v1.18 개발 버전 및 Gazebo 도구 발견. unshare --net EPERM; 격리 SITL 미실행. KOA FC, 실제 COM·키보드, 독립 조종기, 실제 비행 및 Windows 실제 설치는 NOT TESTED. 새 상태 모델은 백엔드 안전 권한 또는 실제 비행 제어 구현이 아니므로 Phase 7-1 전체 완료 또는 Phase 7-2 준비로 판정하지 않는다.

## 남은 작업

새 상태 모델은 UI 메모리 전용이며 실제 세션의 백엔드 권한·안전 검사·명령 기록과 원자적으로 통합되지 않았다. 새 모델에 대한 실제 연결·재생·기록 실패·포커스 상실 등의 종단 간 안전 시험도 아직 없다. 가상 물리 명령 어댑터와 기체 관찰 상태 연결이 없으므로 Phase 7-1은 PARTIAL, Phase 7-2 진입 불가다. 기존 가상 세션 안전 시험 통과는 새 모델의 안전을 증명하지 않는다.
