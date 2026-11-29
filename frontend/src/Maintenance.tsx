import { ParameterPanel } from './ParameterPanel';
import { useEffect, useState } from 'react';
import { useTelemetry } from './Telemetry';
import { sourceText, type Connection } from './Connection';

export function Maintenance({connection}:{connection:Connection}) {
  const telemetry=useTelemetry();
  const armed=telemetry.fields.armed;
  const [notes,setNotes]=useState<string[]>([]);
  const [checked,setChecked]=useState([false,false,false]);
  useEffect(()=>{setChecked([false,false,false]);},[connection.session_id,connection.phase]);
  const active=connection.phase==='CONNECTED' && connection.vehicle!==null;
  const matchingSession=sameSession(connection,telemetry.session_id);
  const now=Date.now();
  const fields=telemetry.fields;
  const observed=(key:string,ttl:number) => matchingSession && currentVehicleField(fields[key],connection,now,ttl) ? fields[key] : undefined;
  const outputs=matchingSession ? activeOutputFields(telemetry.fields,connection,now) : [];
  const armedLive=matchingSession && currentVehicleField(armed,connection,now,5000) && (armed?.text==='ARMED' || armed?.text==='DISARMED');

  return <section id="settings-maintenance" className="connection-panel" aria-label="기체 정비 및 모터 진단">
    <div className="section-heading"><h2>기체 정비 및 모터 진단</h2><span>읽기 전용 · 실제 모터 잠김</span></div>
    <p>수신 경로와 송신자는 인증되지 않습니다. 기체 설정과 실물 확인 전 F450의 모터 번호와 회전 방향은 확정할 수 없습니다.</p>
    <dl className="state-list">
      <div><dt>연결 상태</dt><dd>{active ? sourceText(connection) : 'OFFLINE · 기체 미확인'}</dd></div>
      <div><dt>기체 종류</dt><dd>{active ? `HEARTBEAT 유형 ${connection.vehicle!.vehicle_type} · 출처 미검증` : '확인 불가'}</dd></div>
      <div><dt>Autopilot / ID</dt><dd>{active ? `PX4 (${connection.vehicle!.autopilot_type}) · ${connection.vehicle!.system_id} / ${connection.vehicle!.component_id}` : '확인 불가'}</dd></div>
      <div><dt>연결 방식 / HEARTBEAT</dt><dd>{active ? `${sourceText(connection)} · ${connection.last_heartbeat_ms ? new Date(connection.last_heartbeat_ms).toLocaleString() : '수신 시각 미확인'}` : '확인 불가'}</dd></div>
      <div><dt>PX4 펌웨어 버전</dt><dd>{observed('firmware_version',30000)?.text || '미수신 · 확인 불가'}</dd></div><div><dt>하드웨어 / UID</dt><dd>{observed('hardware_version',30000)?.text || '미확인'} · {observed('vehicle_uid',30000)?.text || '미확인'}</dd></div><div><dt>기능 capability</dt><dd>{observed('capabilities',30000)?.text || '미확인'}</dd></div>
      <div><dt>비행 모드</dt><dd>{observed('mode',5000)?.text || '확인 불가'}</dd></div>
      <div><dt>배터리 / GPS</dt><dd>{observed('battery',10000)?.value ?? '미수신'} % · GPS Fix {observed('gps_fix',5000)?.value ?? '미수신'}</dd></div>
      <div><dt>기체 메시지</dt><dd>{observed('status_text',10000)?.text || '미수신 또는 오래됨'}</dd></div>
      <div><dt>ARM 상태</dt><dd>{active && armedLive ? `${armed.text ?? '확인 불가'} · 수신값` : '확인 불가'}</dd></div>
      <div><dt>출력 채널 원시값</dt><dd>{outputs.length ? outputs.map(({label,value,timestamp})=><span key={label} style={{display:"block"}}>{label}: {value} µs · {new Date(timestamp).toLocaleTimeString()}</span>) : '미수신 또는 오래됨'}</dd></div>
      <div><dt>기체·세션 일치</dt><dd>{matchingSession && active ? '현재 수신 세션 일치 · 송신자 미인증' : '확인 불가'}</dd></div>
      <div><dt>모터별 진단</dt><dd>실제 기체 데이터 미지원 · 상태 확인 불가</dd></div>
      <div><dt>F450 구조</dt><dd>4개 모터 구성 참고 · 실제 기체 구성과 배치 미확인</dd></div>
      <div><dt>정비 모드</dt><dd>읽기 전용 · 실제 시험 비활성</dd></div>
    </dl>
    <h3>센서 수신 상태</h3><p>SYS_STATUS 보고값 · 보정 상태와 실제 동작은 확인할 수 없습니다.</p>
    <ul>{[['자이로',1],['가속도',2],['자기장',4],['기압계',8],['GPS',32]].map(([name,bit])=><li key={name}>{name}: {sensorState(fields,connection,telemetry.session_id,now,Number(bit))}</li>)}</ul>
    <details><summary>MAVLink Inspector · 수신 전용</summary><p>현재 세션과 기체에서 해석된 메시지만 표시 · 최대 64종 · 5초 미수신 시 오래됨 · 필드는 지원되는 해석값만 표시합니다.</p>
    {matchingSession && telemetry.inspector?.length ? <ul>{telemetry.inspector.filter(m=>m.system_id===connection.vehicle?.system_id && m.component_id===connection.vehicle?.component_id).map(m=><li key={m.id}><strong>{m.name} ({m.id})</strong> · {m.system_id}/{m.component_id} · {m.count}회 · 간격 {m.interval_ms===null?'미확인':`${m.interval_ms} ms`} · {m.status==='LIVE' && now>=m.timestamp_ms && now-m.timestamp_ms<=5000?'수신 중':'오래됨'} · {new Date(m.timestamp_ms).toLocaleTimeString()}<ul>{Object.entries(fields).filter(([,f])=>f.source===m.name && f.system_id===m.system_id && f.component_id===m.component_id).map(([key,f])=><li key={key}>{key}: {f.status==='LIVE' && now>=f.timestamp_ms && now-f.timestamp_ms<=5000 ? (f.text ?? f.value ?? '무효') : '오래됨 또는 무효'} {f.unit}</li>)}</ul></li>)}</ul> : <p>수신된 메시지 없음</p>}</details>
    <h3>기체 설정 상태</h3><p>Airframe · Sensors · Radio · Flight Modes · Power · Safety · Actuators: 수신값만으로 설정 확인 불가</p>
    <h3>조종기 채널 · 수신 전용</h3><p>{Array.from({length:18},(_,i)=>{const f=observed(`rc_channel_${i+1}`,3000);return f?.value!==null && f?.value!==undefined ? `CH${i+1}: ${f.value} µs` : null}).filter(Boolean).join(' · ') || '미수신 또는 오래됨'}</p>
    <ParameterPanel connection={connection} telemetry={telemetry}/><p>파라미터 조회·설정 및 비행 모드 변경: 지원하지 않음 · 실제 명령 잠김</p>
    <p>SERVO_OUTPUT_RAW 수신값은 출력 채널 정보이며 모터 할당, 실제 회전 또는 RPM을 증명하지 않습니다. 0을 포함한 값은 해석하지 않은 원시값입니다.</p>
    <p>안전 조건: 실제 시험은 별도 절차와 검증이 필요합니다. 현재 화면은 실제 모터 시험을 수행하지 않습니다.</p>
    <button className="connection-button" disabled>실제 모터 시험 잠김</button>
    <h3>정비 직접 확인</h3><p>사용자 기록이며 기체 상태나 시험 가능 여부를 증명하지 않습니다.</p>{['기체 외관 직접 확인','프로펠러 직접 확인','통신 장치 직접 확인'].map((label,i)=><label key={label} style={{display:'block'}}><input type="checkbox" checked={checked[i]} onChange={e=>setChecked(old=>old.map((v,n)=>n===i?e.target.checked:v))}/> {label}</label>)}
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
      ? [{label:`포트 ${port} 채널 ${i+1}`,value:f.value,timestamp:f.timestamp_ms}] : [];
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

export function sensorState(fields:ReturnType<typeof useTelemetry>['fields'], connection:Connection, session:number|undefined, now:number, bit:number):string {
 if(!sameSession(connection,session)) return '확인 불가';
 const values=['sensors_present','sensors_enabled','sensors_health'].map(key=>fields[key]);
 if(values.some(f=>!f || !currentVehicleField(f,connection,now,10000) || f.value===null || !Number.isInteger(f.value) || f.value<0 || f.value>0xffffffff)) return '미수신 또는 오래됨';
 const [present,enabled,health]=values.map(f=>f.value!);
 const has=(value:number)=>Math.floor(value/bit)%2===1;
 return !has(present)?'보고되지 않음':!has(enabled)?'비활성 보고':has(health)?'정상 보고 · 보정 미확인':'이상 보고';
}
