# FireScene 비행·안전 우선순위와 읽기 전용 진단

기준 `efc525d`, 2026-11-29. 영상·AI·Depth·SLAM과 Phase 8-C 영상 어댑터는 팀원 코드 준비 전까지 보류하며 기존 인터페이스는 보존한다. 실제 기체 명령 및 모터 시험은 잠김, Combined View는 비활성이다.

## 현재 기능과 우선순위

| 영역 | FireScene 현재 상태와 공백 |
|---|---|
| 연결/MAVLink | 직렬과 로컬 전달 수신, PX4 HEARTBEAT 식별, 끊김·진단·세션 관리 구현. 송신자 인증 없음. 실제 하드웨어/Windows 재연결과 신원 검증은 미완료. |
| 계기판/센서 | MAVLink 필드별 수신·만료 및 계기판, 센서 비트 기반 관찰 존재. 기체별 지원 범위와 실제 센서 보정 상태는 별도 검증 필요. |
| ARM/DISARM, 이륙·착륙·홀드·모드 | 개발 전용 내부 가상 모델과 명령 상태·권한·watchdog 존재. SITL 어댑터는 오프라인 상태기계이며 전송 경로가 아니다. 실제 기체 명령과 PX4 ACK/상태 검증은 미구현·미시험. RTL 등 지원은 가상 모델 범위도 확인 필요. |
| 키보드/조종기 | 키보드 미리보기와 내부 가상 입력이 존재하며 실제 기체 송신은 잠김. 물리 조종기, 독립 조종권 회수 및 인계는 미검증. |
| 정비/모터 | 출력 채널 원시값과 읽기 전용 정비 UI. 채널-모터 대응·회전·RPM과 실제 모터 시험은 미지원. |
| 비행 전 점검/Failsafe | 관찰 기반 체크리스트 및 독립 안전 경고·이벤트 구현. PX4 자체 preflight/failsafe와 동일하거나 비행 허가라는 증거가 아님. |
| 임무 | 현장·반경 저장과 기록/재생 구현. MAVLink waypoint 업로드·실행은 미구현. |
| SITL 수신기 | 별도 루프백 읽기 전용 예제이며 송신자가 인증되거나 격리됐음을 입증하지 않는다. 실제 PX4 결합 미검증. |

우선순위: (1) 연결 세션·오래된 데이터 및 진단의 종단 간 회귀, (2) 격리 경계 확립 후 PX4/Gazebo 기동과 읽기 전용 상태 비교, (3) PX4와 QGC의 센서·정비·preflight 보고 필드 및 버전별 호환성 검토. 실제 제어·자동 임무는 독립 조종권과 failsafe, 승인된 SITL 전송 및 ACK/상태 검증을 별도로 충족하기 전 보류한다.

## 이번 변경

정비 패널의 ARM과 출력 표시가 연결 세션뿐 아니라 현재 기체 system/component ID, LIVE 상태 및 수신 시각을 검사한다. ARM은 5초 이내의 명시적 ARMED/DISARMED만 표시하고 출력은 2초 이내의 유한 원시값만 표시한다. 시각이 미래이거나 출처가 다르면 표시하지 않는다. 실제 0은 보존한다. 이것은 인증이나 모든 화면의 세션 일치 보장이 아니다. 프런트엔드 33/33과 TypeScript/Vite 빌드 통과; GUI 및 실제 기체는 이번에 미시험. Vite의 큰 청크 경고는 남는다.

## QGC·PX4 재사용과 라이선스

QGC는 별도 프로그램으로 연결, 기체 설정·센서·비행 모드·안전, 비행 화면과 임무 계획을 비교하고 활용할 수 있다. 기존 FireScene의 QGC 실행 및 수신 전용 전달 경로를 유지한다. PX4의 검증된 비행 모드·Failsafe 및 자동 임무 실행은 PX4의 책임으로 두고 동작을 새로 구현하지 않는다. 기능 사용은 버전·기체별 시험이 필요하다. [QGC UI](https://docs.qgroundcontrol.com/master/en/qgc-user-guide/getting_started/ui_overview.html), [PX4 문서](https://docs.px4.io/main/en/).

현재 QGC 소스는 Apache-2.0/GPLv3 선택형이며 공식 설명은 Apache 선택 시 상용 Qt 라이선스 조건을 명시한다. PX4 소스는 BSD-3-Clause다. [QGC 라이선스](https://github.com/mavlink/qgroundcontrol/blob/master/.github/COPYING.md), [PX4 라이선스](https://github.com/PX4/PX4-Autopilot/blob/main/LICENSE). 직접 코드 복사·링크나 배포 전에는 선택 버전, 파일별 제3자 라이선스, Qt 및 FireScene 배포 조건을 별도 검토한다. 이번 작업에서 외부 코드를 복사하지 않았다.

## Phase 7-D SITL의 필수 장애물

기존 `docs/phase7-sitl-namespace-plan.md`의 실제 시도에서 `/run` 차단 대체와 장치·네트워크 점검 후 PX4가 `px4_daemon: error creating socket`으로 종료했다. PX4 로컬 데몬 AF_UNIX 사용과 정책의 AF_UNIX 거부가 일치하지만 syscall 추적은 없다. 더 강한 파일시스템 격리 후보는 등가 경계가 검증되지 않았으며 실제 실행에 사용하면 안 된다. 다음 작업은 simulator-local AF_UNIX만 허용하면서 host 소켓·추상 소켓·파일/FIFO·장치 및 간접 브리지 경계를 독립 검증하는 설계와 실제 서비스 내 점검이다. 그 후에만 기존 guarded launcher로 PX4/Gazebo 기동과 읽기 전용 수신을 확인한다. 격리 증명 없이 제약을 완화하거나 명령 송신을 시작하지 않는다. ACK/상태, 권한 회수 및 실제 PX4 연동은 미검증이다.
