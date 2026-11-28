export const carrier=[1,1,1,1,1,0,1,0,0,0,0,0];
export const H=[[1,1,-1,-1],[1,-1,1,-1],[1,-1,-1,1],[1,1,1,1]];
export function sample(t,j,f){if(!Number.isInteger(t)||t<0||t>4294967295||!Number.isInteger(j)||j<0||j>2)return -1;let k=t%360,p=(k+4*j)%12;return [k,Math.floor(k/12),(k+120*j)%360,p,carrier[p]][f]??-1;}
export function chips(w,c){if(!Number.isInteger(w)||w<0||w>0xffffff||!Number.isInteger(c)||c<0||c>255)return null;let v=[w>>>16,(w>>>8)&255,w&255,c],s=H[0].map((_,j)=>H.reduce((a,h,i)=>a+h[j]*v[i],0));return [...s,...[0,1,2].map(k=>s.reduce((a,b,i)=>a+b*(i+1)**k,0))];}
