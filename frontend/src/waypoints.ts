export type Waypoint = [number,number];
export function validateRoute(points:Waypoint[], requireComplete=false):string|null {
 if(points.length>100) return '경유점은 최대 100개입니다';
 if(requireComplete && points.length===1) return '경로에는 두 개 이상의 경유점이 필요합니다';
 const seen=new Set<string>();
 for(const p of points){if(!Array.isArray(p)||p.length!==2||!p.every(Number.isFinite)||Math.abs(p[0])>180||Math.abs(p[1])>85)return '유효하지 않은 경유점 좌표입니다';const k=`${p[0]},${p[1]}`;if(seen.has(k))return '중복된 경유점이 있습니다';seen.add(k);}
 return null;
}
export function routeDistance(points:Waypoint[]):number {
 if(validateRoute(points))return 0;
 const r=Math.PI/180;let total=0;for(let i=1;i<points.length;i++){const [a,b]=points[i-1], [c,d]=points[i];const x=(d-b)*r,y=(c-a)*r;const h=Math.sin(x/2)**2+Math.cos(b*r)*Math.cos(d*r)*Math.sin(y/2)**2;total+=6371008.8*2*Math.asin(Math.sqrt(Math.min(1,h)));}return total;
}
