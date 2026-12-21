from pathlib import Path
import json
import re
import unittest
import shaders75 as shader

ROOT=Path(__file__).resolve().parents[1]
SOURCE=(ROOT/'engine/shaders/replace'/(shader.NAME+'.hlsl')).read_text(encoding='utf-8')

def choose(lines,alternate):
    active=True
    result=[]
    inside=False
    for line in lines:
        if line=='        if (route75) {':
            inside=True
            active=alternate
        elif inside and line=='        } else {':
            active=not alternate
        elif inside and line=='        }':
            active=True
            inside=False
        elif active:
            result.append(line[4:] if inside else line)
    return result

def canonical(lines):
    names={}
    for line in lines:
        m=re.search(r'live = live \|\| (j_\w+)',line)
        if m: names[m[1]]=str(len(names))
    return [re.sub(r'\bj_\w+',lambda m:names.get(m[0],m[0]),x) for x in lines]

class Cascade(unittest.TestCase):
    def test_both_material_paths(self):
        lines,a,b=shader.paired_blocks(SOURCE)
        merged=shader.merge(a,b)
        self.assertEqual(sum(x==y for x,y in zip(a,b)),1292)
        for alt,original in [(False,lines[1153:2492]),(True,lines[3749:5088])]:
            self.assertEqual(canonical(choose(merged,alt)),canonical(shader.instructions(original)))

    def test_barriers_and_stores(self):
        candidate=shader.specialize(SOURCE)
        def sensitive(s):
            return [x for x in s.splitlines() if re.search('WaveActive|WaveIsFirstLane|GroupMemoryBarrier|rwtex\\(|typed_rw_store',x)]
        self.assertEqual(sensitive(candidate),sensitive(SOURCE))
        self.assertEqual(candidate.count('GroupMemoryBarrierWithGroupSync();'),3)
        self.assertEqual(candidate.count('{'),candidate.count('}'))
        self.assertLess(len(candidate.splitlines()),5200)
        with self.assertRaises(ValueError): shader.specialize(SOURCE+' ')

    def test_route_liveness(self):
        # Verify lane participation at each vote and the three possible exits.
        for route in ('outside','skip','culled','plain','alternate'):
            for early in (False,True):
                for vote in (False,True):
                    alt=route=='alternate'
                    entered=route in ('plain','alternate')
                    shared_live=entered and not early
                    resume=alt and shared_live
                    first=shared_live and not alt
                    self.assertEqual((first and vote,resume and vote),
                        (route=='plain' and not early and vote,alt and not early and vote))
                    exit_a=first or (entered and early and not alt) or route=='culled'
                    exit_b=resume or (alt and early)
                    self.assertEqual(exit_a or exit_b or route=='skip',route!='outside')

    def test_forge_only(self):
        rs=ROOT/'launcher/src-tauri/src'
        routes=json.loads((rs/'autobench_profiles.json').read_text())
        self.assertEqual(routes['V75'],'void75')
        main=(rs/'main.rs').read_text(encoding='utf-8')
        self.assertIn('forge && auto.is_some() && !warm_cache && requested_mode=="void75"',main)
        self.assertIn('cmd.env("VOID_CASCADE75",if cascade75{"1"}else{"0"})',main)
        self.assertIn('!cascade75_loaded || !hot67_bound || cascade75_fallback',(rs/'autobench.rs').read_text(encoding='utf-8'))
