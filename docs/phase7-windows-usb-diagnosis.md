# Windows USB RX 0바이트 진단

사용자 제공 Preview 2 관찰: USB/COM 감지 및 열기·설정 성공, 115200 baud, RX 0 bytes, 프레임·파싱 오류·HEARTBEAT 0, OS 오류 없음, `RECEIVE_TIMEOUT`, 자동 연결 3회 종료. 바이트가 한 개도 없으므로 MAVLink 파싱보다 앞 단계까지 좁혀지지만 원인 자체는 확정되지 않는다. 해당 관찰은 실제 Windows 사용자 시험이며 이 작업에서 기체를 연결한 것은 아니다.

현재 Windows 경로는 `CreateFileW`의 `GENERIC_READ` 전용·배타 핸들, `GetCommState`, `BuildCommDCBW`, `SetCommState`, `SetCommTimeouts`를 사용한다. `COMMTIMEOUTS`의 MAXDWORD/0/0은 버퍼에 이미 있는 바이트만 즉시 반환하는 설정이며, 빈 읽기는 WouldBlock으로 처리한다. 디코더는 첫 바이트와 유효 프레임·HEARTBEAT를 각각 계수한다. `BuildCommDCBW` 문자열에 DTR/RTS를 명시하지 않으므로 설정된 제어 신호와 물리 회선 상태는 이 진단으로 확인되지 않는다. 상속·드라이버·변환 함수의 동작 차이가 가능하며 원인으로 확정할 수 없다. 읽기 전용 핸들과 CDC 장치의 상호작용도 실기 비교 전 미확인이다.

최신 QGroundControl 공식 소스는 직렬 포트를 설정한 뒤 DTR과 RTS를 명시적으로 다룬다. 이는 사용자가 시험한 QGC 버전이 동일하다는 뜻이 아니며, FireScene은 이번에 신호를 임의로 바꾸거나 쓰기 권한을 추가하지 않았다. PX4 v1.16의 일반 USB 포트는 `SYS_USB_AUTO`와 `USB_MAV_MODE`에 따라 프로토콜이 달라질 수 있으나 KOA 보드·펌웨어의 실제 설정 및 지원은 확인되지 않았다. 설정 변경은 수행하지 않았다.

이번 변경은 RX 0바이트와 바이트 수신 후 유효 HEARTBEAT 없음의 시간 초과 문구를 분리하고, 0바이트가 파싱 이전임과 DTR/RTS 실제 상태 미확인을 화면에 표시한다. 모의 입력 단위 시험은 두 분기의 바이트 수와 첫 바이트 기록을 확인한다. Windows 네이티브 빌드와 실제 FC 재시험은 NOT TESTED이며 연결 해결을 주장하지 않는다.

## Windows 비교 절차

1. 프로펠러 제거 등 적절한 안전 조치를 취하고 FC 전원, 데이터 지원 USB 케이블 및 동일한 COM 장치를 확인한다. 한 번에 한 프로그램만 포트를 열고, 서로 완전히 종료한 후 같은 케이블·포트·전원 조건에서 비교한다.
2. QGroundControl의 버전, 연결 성공 여부와 HEARTBEAT 수신 여부를 기록한다. 가능하면 해당 QGC에서 확인한 USB 프로토콜 관련 설정을 읽기 전용으로 기록한다. 미확인 설정을 추측해 변경하지 않는다.
3. FireScene에서 동일한 COM과 속도로 포트 열기/설정, RX bytes, 첫 바이트, 프레임·파싱 오류·HEARTBEAT·오류 단계를 기록한다. 자동 재시도 횟수와 대기 시간을 포함한다.
4. QGC에서만 수신되면 양 프로그램의 읽기/쓰기 접근, DTR/RTS 및 USB 프로토콜 자동 감지 차이를 다음 조사 후보로 남긴다. 둘 다 0바이트라면 케이블·전원·드라이버·FC USB 설정도 검토한다. 어느 경우도 단독으로 원인을 증명하지 않는다.

공식 근거: [Microsoft COMMTIMEOUTS](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-commtimeouts), [BuildCommDCB](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-buildcommdcbw), [DCB 설정](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-dcb), [QGroundControl SerialLink 소스](https://api.qgroundcontrol.com/master/SerialLink_8cc_source.html), [PX4 1.16 직렬 설정](https://docs.px4.io/v1.16/en/peripherals/serial_configuration).
