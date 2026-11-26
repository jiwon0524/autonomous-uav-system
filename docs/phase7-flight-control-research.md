# Phase 7-1 공식 기술 조사

- [MAVLink Command Protocol](https://mavlink.io/en/services/command.html): 명령 요청, ACK 수신 및 실제 상태 관찰은 별개다. 수락은 동작 완료가 아니다. 중복·지연·타임아웃을 별도 처리한다. [Common Message Set](https://mavlink.io/en/messages/common.html)은 메시지와 필드를 정의한다.
- [PX4 v1.16 ARM/DISARM](https://docs.px4.io/v1.16/en/advanced_config/prearm_arm_disarm): 기체의 arming 검사와 안전 스위치가 우선한다. 강제 ARM, 검사 우회 및 비행 중 강제 모터 정지를 구현하지 않는다. KOA 구현과 독립 조종기 확보 여부는 미확인.
- [PX4 v1.16 Flight Modes](https://docs.px4.io/v1.16/en/concept/flight_modes) 및 [Offboard](https://docs.px4.io/v1.16/en/flight_modes/offboard): 위치와 속도 setpoint는 다른 제어 의미를 가진다. Offboard는 지속적인 외부 proof-of-life가 필요하며 PX4 timeout과 GCS 입력 임대는 별개다. RC 우선권은 설정·모드에 의존하므로 무조건 보장하지 않는다.
- [PX4 Safety](https://docs.px4.io/v1.16/en/config/safety): 통신·센서·배터리 손실 반응은 PX4 설정에 따르며 GCS가 기체의 failsafe를 대체하지 않는다. [QGroundControl](https://docs.qgroundcontrol.com/master/en/qgc-user-guide/fly_view/fly_view_toolbar.html)의 상태 표시도 실제 보고 정보에 의존한다.
- [PX4 Gazebo](https://docs.px4.io/v1.16/en/sim_gazebo_gz/index): 내부 메모리 모델은 SITL이 아니다. 현재 로컬 PX4 체크아웃은 1.16이 아니며 네트워크 격리 unshare가 거부되어 SITL을 실행하지 않았다.
