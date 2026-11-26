# Phase 7-1 최종 안전 및 Phase 7-2 내부 가상 비행

## Phase 7-1 합성 소프트웨어 검증

개발 Tauri 새 명령 경로의 최종 시험 13개 PASS: ARM/DISARM/MODE와 미구현 동작 거부, 지연·5초 시간 초과, 기록 쓰기 실패, 웹뷰 정지 watchdog, 중복/이전 토큰 및 세션, 재생과 합성 QGC 전달 연결의 상호배제, 10회 완료/권한 회수 경합, 연결 손실·배터리·GPS·자세·센서 만료, 실제 X11 포커스 상실 및 상태 적용/관찰 사이 권한 회수. 10회 경합에서는 모두 완료가 먼저였으며 별도 강제 경계 시험에서 취소를 확인했다. 배터리 위험 복구 후 이전 명령·권한의 자동 재개가 없음을 확인했다. 실제 FC는 아니다.

명령 완료는 독립된 LIVE 가상 텔레메트리의 ARM·모드·착륙 상태가 모델과 일치할 때만 표시하도록 보완했다. 이벤트 큐 접수는 디스크 영속화 확인이 아니며 쓰기 실패는 기존 watchdog이 권한을 회수한다. 별도 외부 명령 응답 경로는 없고 이전 세션 명령은 티켓으로 거부한다. 위 결과는 한정된 소프트웨어 시험으로 모든 가능한 경합이나 실제 하드웨어 안전성을 보증하지 않는다. Phase 7-1의 요청된 내부 합성 시험은 PASS다.

## Phase 7-2 모델과 범위

가상 ARM 후 지상에서만 TAKEOFF, 공중에서 HOLD/LAND, 지상 DISARM. 공중 DISARM과 잘못된 상태의 이륙은 거부한다. RETURN은 미지원으로 거부한다. 가상 이륙은 1m 상태 변화이고 착륙은 0m 상태 변화로, 비행 물리나 실제 PX4 재현이 아니다. W/S 및 A/D는 기체 방향 기준, 북/동 좌표로 회전 변환; 방향키는 상승/하강 및 회전이다. 입력 해제는 즉시 중립이며 HOLD는 현재 키를 놓을 때까지 중립을 유지한다. 최소 고도 제한은 0.1m, 단위 시간 단계는 최대 100ms다. 권한 회수 시 가상 속도를 중립화한다.

실제 개발 Tauri GUI에서 ARM, 이륙, 전후/좌우·상승·하강·회전, 반대 입력, 키 해제, HOLD, 공중 DISARM 거부, LAND, DISARM 및 RETURN 거부 PASS. 이동 중 모의 배터리 위험, 실제 X11 포커스 상실, 웹뷰 정지 watchdog에 의한 속도 중립과 이전 토큰 거부 PASS. 실제 물리 키보드 및 Windows GUI는 NOT TESTED다.

TypeScript·프런트엔드 19개·생산 Vite, Rust 기본 및 simulation, Tauri 권한 시험 PASS. 일반 및 simulation feature release에서 정상 읽기 IPC와 기존 가상 IPC 8개 미등록, 별도 virtual_command ACL 거부 PASS. 기존 전체 GUI 42/42는 이전 소스 기준이며 이번에는 변경 영역 GUI를 재시험했다. 기존 10분 내구 시험은 반복하지 않았다.

PX4 실행 파일과 Gazebo 8.15.0은 있으나 PX4 체크아웃은 v1.18 개발 버전이고 `unshare --net`은 EPERM이다. 격리를 우회하지 않았고 PX4 SITL은 NOT TESTED다. 다음 단계에는 PX4 v1.16.0에 맞는 별도 환경 및 실제 FC와 분리된 네트워크를 사용자가 준비해야 한다. 실제 KOA FC·물리 COM·실제 텔레메트리·비행은 NOT TESTED. 공개 Release나 원격 상태를 변경하지 않았다.

증거: `~/FireScene-evidence/phase7/step2/`. Windows RX 0 조사와 별도 노트북 절차는 `phase7-windows-usb-diagnosis.md`.
