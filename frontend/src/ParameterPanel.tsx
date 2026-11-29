import {invoke} from '@tauri-apps/api/core';
import {useEffect,useMemo,useState} from 'react';
import type {Connection} from './Connection';
import type {View,ParameterInfo} from './Telemetry';
import {currentVehicleField,sameSession} from './Maintenance';
import {parameterValue} from './parameterValues';
export function ParameterPanel({connection,telemetry}:{connection:Connection;telemetry:View}) {
 const [message,setMessage]=useState('');
 const [query,setQuery]=useState(''),[descending,setDescending]=useState(false),[snapshot,setSnapshot]=useState<{session:number;items:ParameterInfo[]}|null>(null);
 useEffect(()=>{setSnapshot(null)},[connection.session_id,connection.phase]);
 const now=Date.now(), valid=sameSession(connection,telemetry.session_id), vehicle=connection.vehicle;
 const list=valid ? (telemetry.parameters||[]).filter(p=>p.system_id===vehicle?.system_id&&p.component_id===vehicle.component_id) : [];
 const cap=telemetry.fields.capabilities;
 const encoding=valid && currentVehicleField(cap,connection,now,30000) ? cap?.text : null;
 const rows=useMemo(()=>list.filter(p=>p.name.toLowerCase().includes(query.toLowerCase())).sort((a,b)=>descending?b.name.localeCompare(a.name):a.name.localeCompare(b.name)),[list,query,descending]);
 const baseline=valid && snapshot && snapshot.session===connection.session_id ? snapshot.items : null;
 const before=new Map((baseline||[]).map(p=>[p.name,p])), current=new Set(list.map(p=>p.name));
 const changes=baseline ? list.filter(p=>{const old=before.get(p.name);return !old||old.bits!==p.bits||old.kind!==p.kind}).map(p=>p.name) : [];
 const missing=baseline ? baseline.filter(p=>!current.has(p.name)).map(p=>p.name) : [];
 async function download(){try{const path=await invoke<string>('export_parameters',{session:connection.session_id});setMessage(`내보내기 완료: ${path}`);}catch{setMessage('내보내기 실패 · 연결 세션과 저장 경로 확인');}}

 return <details><summary>Parameters · 수신 전용</summary><p>자발적으로 수신한 값만 표시 · 목록 전체 수신은 확인되지 않았습니다. 송신자 인증 및 값 동기화는 보장되지 않습니다.</p>
 <p>{connection.source==='SIMULATION'?'시뮬레이션 출처 · 미검증':'기체 출처 · 미인증'} · 세션 {valid?connection.session_id:'미확인'} · {list.length}개 / 최대 4096개 · 요청 및 변경 명령 잠김</p>
 <label>파라미터 검색 <input aria-label="파라미터 검색" value={query} onChange={e=>setQuery(e.target.value)}/></label> <button onClick={()=>setDescending(v=>!v)}>이름 {descending?'내림차순':'오름차순'}</button> <button disabled={!list.length} onClick={()=>setSnapshot({session:connection.session_id!,items:list.map(p=>({...p}))})}>현재 스냅샷 보관</button> <button disabled={!list.length} onClick={download}>JSON 내보내기</button>
 <p role="status">{message}</p>
 {baseline && <p>스냅샷 대비 변경·추가: {changes.join(', ')||'없음'} · 미수신: {missing.join(', ')||'없음'} · 부분 목록 비교</p>}
 {rows.length?<ul>{rows.map(p=><li key={p.name}><strong>{p.name}</strong> · {parameterValue(p,encoding)} · 타입 {p.kind} · {p.system_id}/{p.component_id} · index {p.index}/{p.total} · {p.status==='LIVE' && now>=p.timestamp_ms && now-p.timestamp_ms<=30000?'수신':'오래됨'} · {new Date(p.timestamp_ms).toLocaleString()}</li>)}</ul>:<p>수신된 파라미터 없음</p>}
 </details>;
}
