import type {ParameterInfo} from './Telemetry';
export function parameterValue(p:ParameterInfo, capabilities:string|null|undefined):string {
 const buffer=new ArrayBuffer(4), view=new DataView(buffer);view.setUint32(0,p.bits,true);
 if(p.kind===9){const n=view.getFloat32(0,true);return Number.isFinite(n)?String(n):'무효';}
 let flags:bigint;try{flags=BigInt(capabilities||'');}catch{return `인코딩 미확인 · 원본 0x${p.bits.toString(16).padStart(8,'0')}`;}
 const bytewise=(flags&16n)!==0n, cast=(flags&131072n)!==0n;
 if(bytewise&&!cast){switch(p.kind){case 1:return String(view.getUint8(0));case 2:return String(view.getInt8(0));case 3:return String(view.getUint16(0,true));case 4:return String(view.getInt16(0,true));case 5:return String(view.getUint32(0,true));case 6:return String(view.getInt32(0,true));}}
 if(cast&&!bytewise && p.kind>=1 && p.kind<=6){const n=view.getFloat32(0,true);if(Number.isFinite(n)&&Number.isInteger(n))return `${n} · C 변환`;}
 return `인코딩 미확인 · 원본 0x${p.bits.toString(16).padStart(8,'0')}`;
}
