# 모의 명령 상태

ARM, DISARM, TAKEOFF, HOLD, LAND, RETURN, MANUAL, MODE 유형과 LOCKED, REQUESTED, VALIDATING, REJECTED, PENDING, ACKNOWLEDGED, COMPLETED, FAILED, TIMEOUT, CANCELLED 상태를 갖는다. 중복 진행 요청과 구 티켓을 거부하고 5초 만료를 둔다. ACK 이후 별도 모의 관찰이 있어야 COMPLETED다. 시간은 브라우저 단조 시계이며 모델 시험용이지 MAVLink 재전송 구현이 아니다. 실제 명령 처리·PX4 ACK 상관관계·기체 상태 관찰은 미구현이다.
