"""Read monotonic per-queue scheduling audit snapshots, not summed totals."""
import re
KEYS='already_waited completed memo_hits waits queries title shared send untold setup fetch batches lists signals'.split()
PAT=re.compile(r'VOID_SCHEDULE_V1 policy=(baseline|memo) queue=(graphics|compute) '+' '.join(k+r'=(\d+)' for k in KEYS)+r'(?:\s|$)')
class ScheduleAudit:
    def __init__(self): self.policy=None;self.queues={};self.reports=0;self.invalid=0
    def add(self,line):
        if 'VOID_SCHEDULE_V1 ' not in line:return
        m=PAT.search(line)
        if not m:self.invalid+=1;return
        p,q=m.group(1,2);v=dict(zip(KEYS,map(int,m.groups()[2:])))
        if self.policy not in (None,p) or (p=='baseline' and v['memo_hits']) or any(v[k]<n for k,n in self.queues.get(q,{}).items()):self.invalid+=1;return
        self.policy=p;self.queues[q]=v;self.reports+=1
    def result(self):
        if not self.reports:return None
        totals={k:sum(v[k] for v in self.queues.values()) for k in KEYS}
        return dict(policy=self.policy,reports=self.reports,invalid=self.invalid,queues=self.queues,totals=totals,complete=set(self.queues)=={'graphics','compute'},limitations=['Cumulative snapshots include startup; counters may straddle concurrent operations.','Fence queries saved are CPU driver calls, not eliminated GPU waits.','Batch/list counts cover title send_lists/send_groups, not every internal prelude.','No dependency or actual fence wait is bypassed.'])
