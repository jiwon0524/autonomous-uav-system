import { useState } from 'react';
import { useTelemetry } from './Telemetry';
import { sourceText, type Connection } from './Connection';

export function Maintenance({connection}:{connection:Connection}) {
  const telemetry=useTelemetry();
  const armed=telemetry.fields.armed;
  const [notes,setNotes]=useState<string[]>([]);
  const active=connection.phase==='CONNECTED' && connection.vehicle!==null;
  const matchingSession=sameSession(connection,telemetry.session_id);
  const now=Date.now();
  const outputs=matchingSession ? activeOutputFields(telemetry.fields,connection,now) : [];
  const armedLive=matchingSession && currentVehicleField(armed,connection,now,5000) && (armed?.text==='ARMED' || armed?.text==='DISARMED');

  return <section id="settings-maintenance" className="connection-panel" aria-label="기체 정비 및 모터 진단">
    <div className="section-heading"><h2>기체 정비 및 모터 진단</h2><span>읽기 전용 · 실제 모터 잠김</span></div>
    <p>수신 경로와 송신자는 인증되지 않습니다. 기체 설정과 실물 확인 전 F450의 모터 번호와 회전 방향은 확정할 수 없습니다.</p>
    <dl className="state-list">
      <div><dt>연결 상태</dt><dd>{active ? sourceText(connection) : 'OFFLINE · 기체 미확인'}</dd></div>
      <div><dt>기체 종류</dt><dd>{active ? `HEARTBEAT 유형 ${connection.vehicle!.vehicle_type} · 출처 미검증` : '확인 불가'}</dd></div>
      <div><dt>ARM 상태</dt><dd>{active && armedLive ? `${armed.text ?? '확인 불가'} · 수신값` : '확인 불가'}</dd></div>
      <div><dt>출력 채널 원시값</dt><dd>{outputs.length ? outputs.map(({label,value})=><span key={label}>{label}: {value} µs · </span>) : '미수신 또는 오래됨'}</dd></div>
      <div><dt>모터별 진단</dt><dd>실제 기체 데이터 미지원 · 상태 확인 불가</dd></div>
      <div><dt>F450 구조</dt><dd>4개 모터 구성 참고 · 실제 기체 구성과 배치 미확인</dd></div>
      <div><dt>정비 모드</dt><dd>읽기 전용 · 실제 시험 비활성</dd></div>
    </dl>
    <p>SERVO_OUTPUT_RAW 수신값은 출력 채널 정보이며 모터 할당, 실제 회전 또는 RPM을 증명하지 않습니다. 0을 포함한 값은 해석하지 않은 원시값입니다.</p>
    <p>안전 조건: 실제 시험은 별도 절차와 검증이 필요합니다. 현재 화면은 실제 모터 시험을 수행하지 않습니다.</p>
    <button className="connection-button" disabled>실제 모터 시험 잠김</button>
    <div><h3>내부 모의 기록</h3><p>화면 연습용 기록이며 기체 상태 또는 실제 시험 결과가 아닙니다. 화면을 떠나면 삭제됩니다.</p>
      <button className="connection-button" onClick={()=>setNotes(n=>[...n,'모의 점검 표시 · 실제 측정 아님'])}>모의 점검 기록</button>{notes.length>0 && <button className="connection-button" onClick={()=>setNotes([])}>모의 기록 지우기</button>}
      {notes.length ? <ul>{notes.map((note,i)=><li key={i}>{note}</li>)}</ul> : <p>기록 없음</p>}
    </div>
  </section>;
}

export function activeOutputFields(fields:ReturnType<typeof useTelemetry>['fields'], connection:Connection, now:number) {
  if (connection.phase!=='CONNECTED' || !connection.vehicle) return [];
  return [0,1].flatMap(port=>Array.from({length:8},(_,i)=>{
    const f=fields[`servo_output_${port}_${i+1}`];
    return f && currentVehicleField(f,connection,now,2000) && f.value!==null && Number.isFinite(f.value)
      ? [{label:`포트 ${port} 채널 ${i+1}`,value:f.value}] : [];
  }).flat());
}

// Independently polled status snapshots must not turn old or foreign data into live diagnostics.
export function currentVehicleField(field:ReturnType<typeof useTelemetry>['fields'][string] | undefined, connection:Connection, now:number, ttl:number): boolean {
  if (!field || connection.phase!=='CONNECTED' || !connection.vehicle || field.status!=='LIVE') return false;
  const age=now-field.timestamp_ms;
  return Number.isFinite(age) && age>=0 && age<=ttl && field.system_id===connection.vehicle.system_id && field.component_id===connection.vehicle.component_id;
}

// Both values must come from the same backend connection generation.
export function sameSession(connection:Connection, telemetrySession:number|undefined) {
  return connection.phase==='CONNECTED' && Number.isSafeInteger(connection.session_id) && connection.session_id! > 0 && connection.session_id===telemetrySession;
}
