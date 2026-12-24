#!/usr/bin/env python3
"""Compare PC speaker state during controlled mission frames with timer interrupts."""
import importlib.util
import json
import struct
import subprocess
from pathlib import Path
from unicorn import UC_HOOK_CODE,UC_HOOK_INSN
from unicorn.x86_const import UC_X86_INS_IN,UC_X86_INS_OUT,UC_X86_REG_BX
ROOT=Path(__file__).resolve().parents[2]
def module(name,file):
    spec=importlib.util.spec_from_file_location(name,ROOT/'tools/oracle-adapter'/file)
    out=importlib.util.module_from_spec(spec);spec.loader.exec_module(out);return out
mission=module('mission','check_mission_trace.py')
sequence=module('sequence','check_speaker_sequence.py')
fp=mission.fp

def main():
    results={}
    for scenario,steps in (('duel',256),('maneuver',512),('complete',2000),('loss',4000)):
        p=mission.make_probe(scenario)
        sequence.p=p
        p.gate=0xa4;p.divisor=0;p.pending=[]
        p.put_i16(0xa2c0,0);p.write(0xa2c2,b'\0\0');p.put_i16(0x2aca,1)
        p.events=[]
        p.uc.hook_add(UC_HOOK_INSN,sequence.read_port,None,1,0,UC_X86_INS_IN)
        p.uc.hook_add(UC_HOOK_INSN,sequence.write_port,None,1,0,UC_X86_INS_OUT)
        def selector(uc,address,_size,_data):
            if address==fp.BASE+0x963c and p.i16(0x2aca)!=0 and p.i16(0x2af0)!=0:
                bx=uc.reg_read(UC_X86_REG_BX)&0xffff
                p.events.append(sequence.bases.index(bx))
        p.uc.hook_add(UC_HOOK_CODE,selector)
        run=subprocess.run([str(ROOT/'target/debug/examples/mission_speaker_trace'),str(steps),scenario],text=True,capture_output=True,check=True)
        rows=[line.split('\t') for line in run.stdout.splitlines()]
        commands=[];ends=[];expected=[];event_count=0
        for tick,(controls,output) in enumerate(rows,1):
            p.call(0x9610)
            commands.append('t')
            mission.set_inputs(p,[0]*749+[int(c) for c in controls])
            p.events=[];p.call(0x1dc6)
            host=list(map(int,output.split()))
            if host!=[len(p.events)]+p.events:raise AssertionError(f'{scenario} tick={tick} event mismatch')
            commands.extend(f's {kind} 1 32' for kind in p.events)
            event_count+=len(p.events)
            ends.append(len(commands)-1)
            expected.append(sequence.state())
        run=subprocess.run([str(ROOT/'target/debug/examples/speaker_sequence_probe')],input='\n'.join(commands)+'\n',text=True,capture_output=True,check=True)
        actual=[list(map(int,line.split())) for line in run.stdout.splitlines()]
        if len(actual)!=len(commands):raise AssertionError('omitted sequence response')
        for tick,(index,want) in enumerate(zip(ends,expected),1):
            if actual[index]!=want:raise AssertionError(f'{scenario} tick={tick}: DOS={want} Rust={actual[index]}')
        results[scenario]={'ticks':len(rows),'selectors':event_count}
        print(f'{scenario}: {len(rows)} frames, {event_count} selectors, speaker state matched',flush=True)
    report={'source_sha256':fp.SHA256,'scenarios':results,'mismatches':0,
            'scope':'Controlled original mission slices with one simulated ISR before each update; original selectors and PIT/gate state; no startup, VGA, audio-device output, or asynchronous interrupt phase.'}
    (ROOT/'out/verification/mission-trace/mission-speaker-sequence-report.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report))
if __name__=='__main__':main()
