"""Generate bounded filter loops from VOID's pinned cascade shader."""
import re
import shaders75

# (first sample, step length, count). Keep ramp-up, final steps and both
# group votes outside the loops. Each range starts and ends in a live arm.
MARCHES=((2824,48,3),(3400,47,4),(5420,48,3),(5996,47,4))

def coefficients(src):
    vals={k:[] for k in ('scale','cx','cy','radius','weight','flags','upper','lower')}
    for i in range(8):
        t=src[1778+15*i:1793+15*i]
        ring=src[1950+4*i:1954+4*i]
        def lit(line):
            return re.search(r'-?\d+\.\d+f',line)[0]
        flags=int('v37' in t[0]) | (2*int('fneg' in t[3])) | (4*int('fneg' in t[4]))
        vals['scale'].append(lit(t[0]))
        vals['cx'].append(lit(t[3]))
        vals['cy'].append(lit(t[4]))
        vals['flags'].append(str(flags)+'u')
        vals['radius'].append(lit(t[5]))
        vals['weight'].append(re.search(r'0x[0-9a-f]+u',t[13])[0])
        vals['upper'].append(lit(ring[0]))
        vals['lower'].append(lit(ring[1]))
    return vals

def filter_code(src):
    tables=[]
    for key,values in coefficients(src).items():
        ty='uint' if key in ('weight','flags') else 'float'
        tables.append('static const '+ty+' cf76_'+key+'[8] = {'+', '.join(values)+'};')
    # The first two and last two taps have different input lifetimes.
    # Keep them as-is. Preserve the sequence of both accumulators.
    search='''
        uint blockers76 = 0u;
        if (ex) {
            [loop] for (uint tap76=0u; tap76<8u; ++tap76) {
                uint mode76 = cf76_flags[tap76];
                bool swap76 = (mode76 & 1u) != 0u;
                float x76 = cf76_scale[tap76] * asfloat(swap76 ? v37 : v38);
                float y76 = cf76_scale[tap76] * asfloat(swap76 ? v29 : v31);
                v41 = tap76 == 0u ? asuint(fadd(asfloat(v43),asfloat(v41))) : asuint(fadd(asfloat(v41),asfloat(v43)));
                x76 = fmad(cf76_cx[tap76],asfloat(swap76 ? v38 : v37),(mode76 & 2u) != 0u ? fneg(x76) : x76);
                y76 = fmad(cf76_cy[tap76],asfloat(swap76 ? v31 : v29),(mode76 & 4u) != 0u ? fneg(y76) : y76);
                float radius76 = cf76_radius[tap76];
                v44 = asuint(fmad(radius76,x76,asfloat(v44)));
                v42 = asuint(fmad(radius76,y76,asfloat(v26)));
                v42 = asuint(t_0_360.SampleLevel(SAMPLER_00000092_00c00000_14000000_00000000, float2(asfloat(v44),asfloat(v42)),0.0f).x);
                v43 = asuint(fmad(-radius76,asfloat(v32),asfloat(v27)));
                v44 = v25;
                bool hit76 = asfloat(v43) > asfloat(v42);
                blockers76 |= hit76 ? (1u << tap76) : 0u;
                v43 = hit76 ? cf76_weight[tap76] : 0u;
                v40 = asuint(fmad(asfloat(v43),asfloat(v42),asfloat(v40)));
            }
        }'''
    search+=''.join(f'\n        m{12+2*i} = (blockers76 & {1<<i}u) != 0u;' for i in range(8))
    rings='''
        if (ex) {
            [loop] for (uint ring76=0u; ring76<8u; ++ring76) {
                v36 = asuint(pmin(cf76_upper[ring76],asfloat(v31)));
                v36 = asuint(saturate(fadd(cf76_lower[ring76],asfloat(v36))));
                v36 = (blockers76 & (1u << ring76)) != 0u ? 0u : v36;
                v35 = asuint(fadd(asfloat(v35),asfloat(v36)));
            }
        }'''
    return '\n'.join(tables),search,rings

def march(src,start,width,count):
    # Use the final iteration's scratch allocation. The first sample uses
    # different input registers. All subsequent UVs are carried by v27/v28.
    body=shaders75.instructions(src[start-1+(count-1)*width:start-1+count*width])
    first='asfloat(v26), asfloat('+('v28' if width==48 else 'v27')+')'
    if first not in src[start-1] or 'asfloat(v27), asfloat(v28)' not in body[0]:
        raise ValueError('Unexpected contact coordinates')
    body[0]=body[0].replace('asfloat(v27), asfloat(v28)',
        'asfloat(step76 == 0u ? v26 : v27), asfloat(step76 == 0u ? '+('v28' if width==48 else 'v27')+' : v28)')
    # One forward skip and one join, both strictly local to this iteration.
    jump=next(i for i,l in enumerate(body) if 'live = !(!ex)' in l)
    join=next(i for i,l in enumerate(body) if 'live = live ||' in l)
    if body[jump].split()[0]!=body[join].split()[4].rstrip(';'):
        raise ValueError('Unexpected contact control flow')
    if body[jump+1:jump+3]!=['    }','    if (live) {'] or body[join+1]!='    if (live) {':
        raise ValueError('Unexpected contact block boundaries')
    body=body[:jump]+['        if (ex) {']+body[jump+3:join]+body[join+2:]
    return '\n'.join(['        [loop] for (uint step76=0u; step76<'+str(count)+'u; ++step76) {',
                      *('    '+l for l in body),'        }'])

def specialize(text):
    result=shaders75.specialize(text)
    src=text.splitlines()
    tables,search,rings=filter_code(src)
    def replace_once(old,new):
        nonlocal result
        if result.count(old)!=1: raise ValueError('V76 cascade source changed')
        result=result.replace(old,new)
    anchor='static const uint MAT_FLAGS[32]'
    replace_once(anchor,tables+'\n'+anchor)
    for start,end,new in ((1779,1898,search),(1951,1982,rings)):
        replace_once('\n'.join(shaders75.instructions(src[start-1:end])),new)
    for start,width,count in MARCHES:
        replace_once('\n'.join(src[start-1:start-1+width*count]),march(src,start,width,count))
    return result
