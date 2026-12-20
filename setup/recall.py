"""Parse Recall v1 cumulative snapshots. Never treat candidates as proven redundant."""
import re
KEYS="drains upload_ops upload_parts copy_ops copy_parts shows repeat_pairs chain_parts truncated self_copies queued_copy_parts queued_copy_bytes reuse_shown reuse_kept reuse_misses reads_saved read_bytes_saved kept_entered dropped dropped_bytes skipped".split()
PAT=re.compile(r"VOID_RECALL_V1 " + " ".join(k+r"=(\d+)" for k in KEYS)+r"(?:\s|$)")
def parse_line(line):
    m=PAT.search(line)
    return dict(zip(KEYS,map(int,m.groups()))) if m else None
class Audit:
    def __init__(self): self.reports=0;self.invalid=0;self.totals={}
    def add(self,line):
        if "VOID_RECALL_V1 " not in line:return
        v=parse_line(line)
        if v is None or v["skipped"]!=0 or any(v[k]<n for k,n in self.totals.items()):self.invalid+=1;return
        self.totals=v;self.reports+=1
    def result(self):
        return dict(reports=self.reports,invalid=self.invalid,totals=self.totals,limitations=["Cumulative snapshot, not a sum of snapshots; final seconds may be absent.","Queued byte counts are not physical GPU bandwidth; chain and repeat candidates are not proof of redundant operations.","Tracking is bounded per drain; capped drains may undercount candidates.","No GPU operations skipped."]) if self.reports else None

RESIDENCY_KEYS='requests ghost_reloads history_collisions evictions evicted_bytes decisions considered changed_victims score_delta'.split()
RESIDENCY_PAT=re.compile(r'VOID_RECALL_RESIDENCY_V1 policy=(lru|adaptive) '+ ' '.join(k+r'=(\d+)' for k in RESIDENCY_KEYS)+r'(?:\s|$)')
class ResidencyAudit:
    def __init__(self): self.policy=None;self.reports=0;self.invalid=0;self.totals={}
    def add(self,line):
        if 'VOID_RECALL_RESIDENCY_V1 ' not in line:return
        m=RESIDENCY_PAT.search(line)
        if not m:self.invalid+=1;return
        policy=m[1];v=dict(zip(RESIDENCY_KEYS,map(int,m.groups()[1:])))
        if self.policy not in (None,policy) or any(v[k]<n for k,n in self.totals.items()) or (policy=='lru' and v['changed_victims']):self.invalid+=1;return
        self.policy=policy;self.totals=v;self.reports+=1
    def result(self):
        if not self.reports:return None
        t=self.totals
        return dict(policy=self.policy,reports=self.reports,invalid=self.invalid,totals=t,ghost_reloads_per_1000_requests=1000*t['ghost_reloads']/max(1,t['requests']),evictions_per_1000_requests=1000*t['evictions']/max(1,t['requests']),changed_victim_pct=100*t['changed_victims']/max(1,t['decisions']),limitations=['Cumulative full-session counts include loading; compare matched gameplay routes and durations.','Bounded name history: collisions/age lose observations; a ghost reload is a subsequent absent-name request, not proof of avoided work.','No change to memory caps, resource ownership or GPU commands.'])
