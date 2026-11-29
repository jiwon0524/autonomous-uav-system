import type { SafetyView, View } from './Telemetry';
// Observations only; never an assertion of flight readiness.
export type Observation = {name:string; state:string};
export function preflightObservations(s:SafetyView, t:View, now:number):Observation[] {
  const available=t.connected && s.reachable===true && Number.isSafeInteger(s.session) && s.session>0 && t.session_id===s.session && s.source!=='OFFLINE' && s.connection==='INFORMATION';
  const identity=t.fields.armed;
  const validIdentity=!!identity && Number.isSafeInteger(identity.system_id) && identity.system_id>0 && Number.isSafeInteger(identity.component_id) && identity.component_id>0;
  const live=(key:string,ttl:number)=>{
    const f=t.fields[key], age=now-(f?.timestamp_ms ?? 0);
    return !!f && validIdentity && f.system_id===identity?.system_id && f.component_id===identity?.component_id && f.status==='LIVE' && ((f.value!==null && Number.isFinite(f.value)) || (typeof f.text==='string' && f.text.length>0)) && Number.isFinite(age) && age>=0 && age<=ttl;
  };
  const heartbeat=available && live('armed',5000);
  const value=(v:string,valid:boolean)=>heartbeat && valid && v!=='UNKNOWN' ? v : '미확인';
  return [
    {name:'FC 연결 / HEARTBEAT',state:heartbeat?`${s.source} · 수신 중 · 출처 미인증`:'미확인'},
    {name:'기체 식별',state:heartbeat?`${s.source} · 세션에서 식별됨 · 인증되지 않음`:'미확인'},
    {name:'통신 손실',state:heartbeat?'현재 HEARTBEAT 수신 중 · 향후 연결은 미확인':'미확인'},
    {name:'ARM 상태',state:value(s.armed,live('armed',5000))},
    {name:'센서 상태',state:value(s.sensors,['sensors_present','sensors_enabled','sensors_health'].every(k=>live(k,10000)))},
    {name:'배터리',state:value(s.battery,live('battery',10000))},
    {name:'GPS',state:value(s.gps,live('gps_fix',5000) && live('satellites',5000))},
    {name:'비행 모드',state:value(s.mode,live('mode',5000))},
    {name:'조종 권한',state:'실제 기체 제어 잠김 · 외부 권한 미확인'},
    {name:'기체 위치',state:'별도 위치 확인 필요'},
    {name:'연결 품질',state:'지연·손실률 미측정'},
  ];
}
