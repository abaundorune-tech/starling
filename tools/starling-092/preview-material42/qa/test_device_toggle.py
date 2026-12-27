#!/usr/bin/env python3
"""Optional gated user-entry test for a consenting, isolated Android QA device.
Start on the Material 3 setting, ON. Give the center of THAT switch and a static area
of themed controls. Captures screenshots in RAM only, crops before comparison. No install,
network, accounts, taps outside the checked app, data clear, force-stop or private files.
"""
import argparse, io, re, statistics, subprocess, time
from verify_upgrade import PKG, check

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--serial',required=True); p.add_argument('--tap',nargs=2,type=int,required=True,metavar=('X','Y'))
    p.add_argument('--crop', nargs=4,type=int,required=True,metavar=('X1','Y1','X2','Y2'))
    p.add_argument('--isolated-qa-device',action='store_true',required=True); a=p.parse_args()
    from PIL import Image,ImageChops,ImageStat
    def adb(*args):return subprocess.run(['adb','-s',a.serial,*map(str,args)],check=True,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=20).stdout
    def identity():
        resumed=adb('shell','dumpsys','activity','activities',PKG).decode(errors='replace')
        # Fail closed when another package overlays the tested screen or on an unrecognized OS.
        lines=[x for x in resumed.splitlines() if re.search(r'\b(?:mResumedActivity|topResumedActivity)\s*[:=]',x)]
        check(lines and all(PKG+'/' in x for x in lines),'Preview is not the sole reported resumed activity')
        component=re.search(re.escape(PKG)+r'/[\w.$]+',lines[0]).group()
        pid=adb('shell','pidof',PKG).decode().strip()
        check(re.fullmatch(r'[0-9]+',pid),'One foreground game PID required')
        return pid,component
    def full(): return Image.open(io.BytesIO(adb('exec-out','screencap','-p'))).convert('RGB')
    pre=identity(); im=full(); w,h=im.size; l,t,r,b=a.crop; x,y=a.tap
    check(0<=x<w and 0<=y<h and 0<=l<r<=w and 0<=t<b<=h,'Tap/crop outside device screenshot')
    check(not(l<=x<r and t<=y<b),'Choose a themed region other than the switch itself')
    def samples():
        result=[]
        for _ in range(3):
            check(identity()==pre,'Process/activity changed')
            f=full(); check(f.size==(w,h),'Screen changed orientation')
            result.append(f.crop((l,t,r,b)).resize((64,64)));time.sleep(.2)
        return result
    def metric(i,j):return sum(ImageStat.Stat(ImageChops.difference(i,j)).mean)/3
    def dist(left,right):return statistics.median(metric(i,j) for i in left for j in right)
    def tap():
        check(identity()==pre,'Not in the original Preview activity')
        adb('shell','input','tap',x,y);time.sleep(.8)
    on=samples()
    tap()
    off=samples()
    tap()
    again=samples()
    noise=max(1,max(metric(s[0],s[-1]) for s in (on,off,again)))
    d1,d2,d3=dist(on,off),dist(off,again),dist(on,again)
    check(min(d1,d2)>max(3,3*noise),f'Theme change not distinguishable ({d1:.1f}/{d2:.1f}, noise {noise:.1f})')
    check(d3<max(3,2*noise) and d3<min(d1,d2)/2,'Second tap did not restore original appearance')
    print(f'PASS: themed area changed/restored in original PID/activity: OFF Δ={d1:.1f}, ON Δ={d2:.1f}, round trip Δ={d3:.1f}. This does not certify every screen or network support.')
if __name__=='__main__':main()
