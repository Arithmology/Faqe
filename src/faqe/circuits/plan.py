import collections


def layout(edges, path, cuts):
    axes = [tuple(i for i in a if i not in cuts) for a in edges]
    nodes = list(range(len(edges)))
    on_gpu = [False] * len(nodes)
    steps = []
    cost = collections.Counter()
    for i, j in path:
        a, b = nodes[i], nodes[j]
        for r in sorted([i, j], reverse=True):
            nodes.pop(r)
        if len(axes[a]) < len(axes[b]):
            a, b = b, a
        x, y = axes[a], axes[b]
        h = tuple(e for e in x if e in y)
        extra = [e for e in y if e not in x]
        out = tuple(
            e if e not in h else extra.pop(0) for e in x if e not in h or extra
        ) + tuple(extra)
        assert set(out) == set(x) ^ set(y)
        w = len(out) + len(h)
        for e in set(x) | set(y):
            cost[e] += 1 << w
        z = len(axes)
        nodes.append(z)
        axes.append(out)
        on_gpu.append(on_gpu[a] or on_gpu[b] or w >= 15)
        steps.append((a, b, z, h))
    assert nodes == [len(axes) - 1] and not axes[-1]
    steps.sort(key=lambda t: on_gpu[t[2]])
    # Largest first allocation across non-overlapping live intervals. All leaves
    # are filled before execution. Scratch is separate for parallel reductions.
    lives = [[-1, -1] for _ in axes]
    for k, (a, b, z, h) in enumerate(steps):
        lives[a][1] = lives[b][1] = k
        lives[z][0] = k
    lives[-1][1] = len(steps)
    sizes = [1 << len(x) for x in axes]
    offs = {}
    for i in sorted(range(len(axes)), key=lambda i: -sizes[i]):
        s, e = lives[i]
        p = 0
        for lo, hi in sorted(
            (p, p + sizes[j])
            for j, p in offs.items()
            if lives[j][0] <= e and lives[j][1] >= s
        ):
            if p + sizes[i] <= lo:
                break
            p = max(p, hi)
        offs[i] = p
    peak = max(p + sizes[i] for i, p in offs.items())
    return steps, axes, on_gpu, offs, peak, cost
