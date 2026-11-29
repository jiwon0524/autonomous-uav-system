import {useEffect,useState} from 'react';
import {routeDistance,validateRoute,type Waypoint} from './waypoints';
export function WaypointEditor({points,onChange,adding,onAdding}:{points:Waypoint[];onChange:(v:Waypoint[])=>void;adding:boolean;onAdding:(v:boolean)=>void}) {
 const [selected,setSelected]=useState<number|null>(null),[lon,setLon]=useState(''),[lat,setLat]=useState(''),[error,setError]=useState('');
 useEffect(()=>{if(selected!==null && selected>=points.length)setSelected(null)},[points.length,selected]);
 function select(i:number){setSelected(i);setLon(String(points[i][0]));setLat(String(points[i][1]));setError('');}
 function edit(){if(selected===null)return;const x=lon.trim(),y=lat.trim();if(!x||!y){setError('좌표를 입력하세요');return;}const next=points.map((p,i)=>i===selected?[Number(x),Number(y)] as Waypoint:p);const invalid=validateRoute(next);if(invalid){setError(invalid);return;}onChange(next);setError('');}
 function move(i:number,delta:number){const j=i+delta;if(j<0||j>=points.length)return;const next=points.slice();[next[i],next[j]]=[next[j],next[i]];onChange(next);setSelected(j);}
 return <section className="connection-panel" aria-label="경유점 계획"><div className="section-heading"><h3>경유점 계획 · 미검증</h3><span>계획 전용 · 업로드 및 비행 불가</span></div>
 <p>건물·장애물·지형·공역은 검증되지 않았습니다. 거리는 지표면 직선 합계이며 고도는 포함하지 않습니다.</p>
 <button type="button" aria-pressed={adding} onClick={()=>onAdding(!adding)}>{adding?'지도 경유점 추가 종료':'지도에서 경유점 추가'}</button> <button type="button" disabled={!points.length} onClick={()=>{onChange([]);setSelected(null);onAdding(false)}}>경로 초기화</button>
 <span> {points.length}개 · 거리 {routeDistance(points).toFixed(1)} m</span>{adding&&<p role="status">지도를 클릭하면 경유점이 추가됩니다.</p>}
 {points.length?<ol>{points.map((p,i)=><li key={i}><button type="button" aria-pressed={selected===i} onClick={()=>select(i)}>{i+1}. {p[1].toFixed(6)}, {p[0].toFixed(6)}</button> <button type="button" disabled={i===0} onClick={()=>move(i,-1)} aria-label={`${i+1}번 위로`}>↑</button> <button type="button" disabled={i===points.length-1} onClick={()=>move(i,1)} aria-label={`${i+1}번 아래로`}>↓</button> <button type="button" onClick={()=>{onChange(points.filter((_,n)=>n!==i));setSelected(null)}} aria-label={`${i+1}번 삭제`}>삭제</button></li>)}</ol>:<p>경유점 없음</p>}
 {selected!==null&&points[selected]&&<div><label>경도 <input aria-label="경유점 경도" value={lon} onChange={e=>setLon(e.target.value)}/></label><label>위도 <input aria-label="경유점 위도" value={lat} onChange={e=>setLat(e.target.value)}/></label><button type="button" onClick={edit}>좌표 적용</button></div>}{error&&<p role="alert">{error}</p>}
 </section>;
}
