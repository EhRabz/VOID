"""Lower the lifted cascade shader's forward branches to structured HLSL.

The register programs use an explicit per-lane program counter (live plus
one re-entry bit per target). A closed single-entry region with one incoming
skip edge can use actual shader control flow instead. Keep crossing edges,
joins, group barriers and wave operations in their original scope.
"""
import re

EDGE = re.compile(r"        (j_[0-9a-f]{5}) = \1 \|\| \((!ex|!scc|!vcc|true)\); live = !\(\2\); // ([0-9a-f]{5})")
JOIN = re.compile(r"    live = live \|\| (j_[0-9a-f]{5}); // ([0-9a-f]{5})")


def regions(lines):
    edges, joins, fixed = {}, {}, []
    for i, line in enumerate(lines):
        if m := EDGE.fullmatch(line):
            edges.setdefault(m[1], []).append((i, m[2], m[3]))
        elif m := JOIN.fullmatch(line):
            if m[1] != 'j_' + m[2] or m[1] in joins:
                raise ValueError("Unexpected shadow join")
            joins[m[1]] = i
        elif "live =" in line and 'bool ex =' not in line:
            raise ValueError("Unknown shader control flow")
        if 'GroupMemoryBarrier' in line or 'Wave' in line or 'wave_flags[' in line:
            fixed.append(i)
    if len(joins) != 159 or sum(map(len, edges.values())) != 169 or set(edges) - set(joins) != {'j_07e70'}:
        raise ValueError("Cascade program changed. Recheck its control flow before rebuilding AY.")
    starts, ends = {}, {}
    for label, end in joins.items():
        incoming = edges[label]
        if len(incoming) != 1:
            continue
        start, predicate, pc = incoming[0]
        if predicate == 'true' or end <= start or lines[start+1] != '    }':
            continue
        if any(start < k < end for k in fixed):
            continue
        # A label in a skipped range may never reactivate a lane that
        # entered from the outside. A jump out retains its original flag.
        if any(start < target < end and any(e[0] < start for e in edges[other])
               for other, target in joins.items()):
            continue
        if any(start < other_end < end and s < start for s, other_end in
               ((a,b[0]) for a,b in starts.items())):
            continue
        starts[start] = (end, predicate[1:], pc)
        ends[end] = start
    return starts, ends


def lower(source):
    lines = source.splitlines()
    starts, ends = regions(lines)
    stack, out = [], []
    for i, line in enumerate(lines):
        if i in starts:
            end, test, pc = starts[i]
            # This is inside the original if (live). The closing brace
            # immediately following the edge is consumed below. On a skip,
            # live stays true exactly as after the old join.
            line = f'        if ({test}) {{ // structured fallthrough {pc}'
            stack.append(end)
        elif i - 1 in starts:
            continue
        elif i in ends:
            if stack.pop() != i:
                raise ValueError("Overlapping shadow regions")
            line = '        }\n    }'
        out.append(line)
    if stack or len(starts) < 80:
        raise ValueError("Incomplete cascade control lowering")
    return '\n'.join(out)+'\n'
