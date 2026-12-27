// Writes the two tables of docs/performance.md's "From one CPU to eight" from results.csv and warm.csv.
const fs=require('fs');
const read=f=>{const [h,...r]=fs.readFileSync(f,'utf8').trim().split(/\r?\n/);const k=h.split(',');return r.map(l=>Object.fromEntries(l.split(',').map((v,i)=>[k[i],isNaN(v)||v===''?v:+v])))};
const med=a=>{a=[...a].sort((x,y)=>x-y);const n=a.length;return n%2?a[(n-1)/2]:(a[n/2-1]+a[n/2])/2};
const f=n=>Math.round(n).toLocaleString('en-US');
const WARMED=['aspnet-minimal','spring-boot'];
const rows=read(process.argv[2]).filter(r=>!WARMED.includes(r.app)).concat(read(process.argv[3]));
const NAMES={corten:'Corten','corten-per-core':'Corten, `per_core()`',axum:'Axum',ntex:'ntex',proa:'Proa',drogon:'Drogon',gin:'Gin','aspnet-minimal':'ASP.NET Core \\*',express:'Express',fastapi:'FastAPI','spring-boot':'Spring Boot \\*'};
for(const w of ['json','baseline']){
 const out=Object.keys(NAMES).map(a=>{const g=c=>rows.filter(r=>r.app===a&&r.work===w&&r.cpus===c);const m=(c,k)=>med(g(c).map(r=>r[k]));
  const spread=Math.max(...[1,2,4,8].map(c=>{const v=g(c).map(r=>r.rps);return (Math.max(...v)-Math.min(...v))/med(v)*100}));
  const ms=c=>{const v=m(c,'p99_us')/1000;return v>=100?f(v):v.toFixed(1)};
  return {k:m(8,'rps'),l:`| ${NAMES[a]} | ${[1,2,4,8].map(c=>f(m(c,'rps'))).join(' | ')} | ${(m(8,'rps')/m(1,'rps')).toFixed(1)} | ${ms(1)} / ${ms(8)} | ${m(1,'cpu_us_per_request').toFixed(1)} / ${m(8,'cpu_us_per_request').toFixed(1)} | ${spread.toFixed(0)}% |`}});
 console.log(`\n${w}\n| Server | 1 CPU | 2 CPUs | 4 CPUs | 8 CPUs | 8 against 1 | p99 ms, 1 / 8 CPUs | CPU µs a request, 1 / 8 CPUs | Widest range |\n|---|---|---|---|---|---|---|---|---|`);
 out.sort((a,b)=>b.k-a.k).forEach(o=>console.log(o.l));}
