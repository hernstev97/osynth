// Kleine Helfer für die Entwürfe (nur Bild, keine Bedienung).
function steps(muster, farbe){
  let h='<div class="steps" style="--c:'+farbe+'">';
  for(let i=0;i<muster.length;i++){
    const z=muster[i]; const g=(Math.floor(i/4)%2)?' g':''; const q=(i%4===3&&i<muster.length-1)?' q':'';
    h+='<i class="'+(z==='x'?'x':z==='o'?'x lo':'')+g+q+'"></i>';
  }
  return h+'</div>';
}
function zeile(name,farbe,muster,winkel){
  return '<div class="srow" style="--c:'+farbe+'"><div class="nm"><u></u>'+name+'</div><span class="ms">M</span><span class="ms">S</span><span class="kn" style="--a:'+(winkel||20)+'deg"></span>'+steps(muster,farbe)+'</div>';
}
// Mini-Vorschau eines Musters im Clip: Punkte je Zeile
function punkte(zeilen, wiederholen){
  let s='<svg viewBox="0 0 '+(16*wiederholen)+' '+(zeilen.length+1)+'" preserveAspectRatio="none">';
  for(let w=0;w<wiederholen;w++) zeilen.forEach((m,r)=>{ for(let i=0;i<16;i++) if(m[i]==='x'||m[i]==='o') s+='<rect x="'+(w*16+i+.15)+'" y="'+(r+.35)+'" width=".7" height=".55" fill="#fff" opacity="'+(m[i]==='o'?.5:.9)+'"/>';});
  return s+'</svg>';
}
function noten(n){ let s='<svg viewBox="0 0 64 10" preserveAspectRatio="none">'; for(let i=0;i<n.length;i++) s+='<rect x="'+n[i][0]+'" y="'+n[i][1]+'" width="'+n[i][2]+'" height="1" fill="#fff" opacity=".85"/>'; return s+'</svg>'; }
function welle(seed){ let s='<svg viewBox="0 0 200 20" preserveAspectRatio="none"><path fill="#fff" opacity=".8" d="M0 10'; let a=seed; for(let x=0;x<200;x++){a=(a*9301+49297)%233280; const h=(x%25<3?8:1+a/233280*4)*(1-(x%25)/40); s+=' L'+x+' '+(10-h);} for(let x=199;x>=0;x--){a=(a*9301+49297)%233280; const h=(x%25<3?8:1+a/233280*4)*(1-(x%25)/40); s+=' L'+x+' '+(10+h);} return s+'Z"/></svg>'; }
const M={kick:'x...x...x...x...',snare:'....x.......x...',clap:'....x.......x..o',hatz:'..x...x...x...x.',hato:'..........x.....',perc:'...o..x....o..x.',hat16:'xoxoxoxoxoxoxoxo',kick2:'x..x..x...x.x...'};
