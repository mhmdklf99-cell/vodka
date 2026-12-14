#!/usr/bin/env python3
"""Capture one run, then summarize its actual present intervals using stdlib."""
import argparse
import csv
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
ANSI = re.compile(r'\x1b\[[0-9;]*m')


def sample(out, done):
    # Read-only system counters and scheduler totals. No assumptions about PID stability.
    with (out/'scheduler.csv').open('x', newline='') as f:
        rows = csv.writer(f)
        rows.writerow(['unix_ns', 'pid', 'tid', 'comm', 'runtime_ns', 'runqueue_ns', 'slices'])
        while not done.is_set():
            stamp = time.time_ns()
            for proc in Path('/proc').glob('[0-9]*'):
                try:
                    if proc.stat().st_uid != os.getuid() or proc.joinpath('comm').read_text().strip().lower() not in ('vodka','vodka.exe'):
                        continue
                    for task in (proc/'task').iterdir():
                        try:
                            name = (task/'comm').read_text().strip()
                            fields = (task/'schedstat').read_text().split()
                            rows.writerow([stamp,proc.name,task.name,name,*fields[:3]])
                        except OSError:
                            continue
                except OSError:
                    continue
            f.flush()
            done.wait(1)


def parse(log):
    frames, memory, config = [], [], []
    for raw in log:
        line = ANSI.sub('',raw).strip()
        if any(tag in line for tag in ('UMA_CONFIG ', 'UMA_OPTIONS ', 'settings ', 'settings:', 'console ', 'resolution ', 'FSR not there', 'swap chain:', 'vodka build')):
            config.append(line)
        for tag, rows in [('UMA_FRAME ',frames),('UMA_MEMORY ',memory)]:
            if tag not in line:
                continue
            values = {k:int(v) for k,v in re.findall(r'(\w+)=(\d+)',line.split(tag,1)[1])}
            utc = re.search(r'\d{4}-\d\d-\d\dT[\d:.]+Z',line)
            values['utc'] = utc[0] if utc else ''
            rows.append(values)
    return frames, memory, config


def summary(frames,start=0,seconds=None):
    if not frames:
        raise ValueError('No UMA_FRAME samples. Use the trace or combined executable.')
    for a,b in zip(frames,frames[1:]):
        if b['seq'] != a['seq']+1 or b['t_us'] < a['t_us']:
            raise ValueError('Noncontiguous frame stream. Inspect the raw log.')
    # The first observation includes startup activity prior to the clock origin.
    rows = [r for r in frames[1:] if r['t_us'] >= start*1e6 and
            (seconds is None or r['t_us'] < (start+seconds)*1e6)]
    if not rows or any(r['dt_us'] <= 0 or r['fg'] or r['xefg'] for r in rows):
        raise ValueError('Empty window, zero interval or frame generation active.')
    dt = sorted(r['dt_us'] for r in rows)
    total = sum(dt)
    p = lambda fraction: dt[math.ceil(len(dt)*fraction)-1]/1000
    denom = sum(r['workers']*r['dt_us'] for r in rows)
    return dict(intervals=len(rows),first_seq=rows[0]['seq'],last_seq=rows[-1]['seq'],
                seconds=total/1e6,presents_per_second=len(dt)*1e6/total,
                p50_ms=p(.50),p95_ms=p(.95),p99_ms=p(.99),
                over_30fps_budget=sum(x*30>1000000 for x in dt),
                queue_submits_per_second=sum(r['submits'] for r in rows)*1e6/total,
                translator_busy_ratio=sum(r['busy_us'] for r in rows)/denom if denom else None,
                upload_bytes=sum(r['upload_bytes'] for r in rows))


def analyse(out, start, seconds):
    with (out/'runtime.log').open(errors='replace') as f:
        frames, memory, config = parse(f)
    for name, rows in [('frames',frames),('memory',memory)]:
        if rows:
            with (out/(name+'.csv')).open('w',newline='') as f:
                writer = csv.DictWriter(f,fieldnames=list(rows[0]))
                writer.writeheader()
                writer.writerows(rows)
    (out/'config.txt').write_text('\n'.join(config)+'\n')
    stats = summary(frames,start,seconds)
    text = json.dumps(stats,indent=2)
    (out/'summary.json').write_text(text+'\n')
    print(text)


def main():
    parser=argparse.ArgumentParser()
    parser.add_argument('output',type=Path)
    parser.add_argument('--start',type=float,default=0)
    parser.add_argument('--seconds',type=float)
    parser.add_argument('--analyse',action='store_true')
    parser.add_argument('--scheduler',action='store_true')
    # Options after a literal -- are passed unchanged to the launcher.
    argv=sys.argv[1:]
    split=argv.index('--') if '--' in argv else len(argv)
    args=parser.parse_args(argv[:split])
    out=args.output
    if not args.analyse:
        if not argv[split+1:]:
            parser.error('Pass -- followed by launcher options and GAME')
        out.mkdir(parents=True,exist_ok=False)
        cmd=[str(HERE/'launch'),'--trace',*argv[split+1:]]
        exe=HERE.parent.parent/'vodka.exe'
        (out/'run.json').write_text(json.dumps(dict(command=cmd,unix_ns=time.time_ns(),
            sha256=hashlib.sha256(exe.read_bytes()).hexdigest()),indent=2))
        done=threading.Event()
        sampler=threading.Thread(target=sample,args=(out,done))
        if args.scheduler:
            sampler.start()
        try:
            with (out/'runtime.log').open('xb') as f:
                result=subprocess.run(cmd,stdout=f,stderr=subprocess.STDOUT)
        finally:
            done.set()
            if args.scheduler:
                sampler.join()
        if result.returncode:
            print('Launch failed. Inspect runtime.log.',file=sys.stderr)
            return result.returncode
    try:
        analyse(out,args.start,args.seconds)
    except (KeyError,ValueError) as exc:
        print('Cannot summarize:',exc,file=sys.stderr)
        return 2
    return 0


if __name__=='__main__':
    sys.exit(main())
