#!/usr/bin/env python3
"""Check all QA Java sources against SDK 36, and execute actual folder/provider policy on a host."""
import argparse
from collections import defaultdict
import hashlib
from pathlib import Path
import re
import shutil
import subprocess

PKG="io.github.juanluci.starling"
ANDROID=Path("packaging/android/java")
SRC=ANDROID / PKG.replace('.','/')

def grab(source, sig):
    start=source.index(sig)
    brace=source.index('{',start)
    end=brace+1
    n=1
    while n:
        n+=(source[end]=='{')-(source[end]=='}')
        end+=1
    return source[start:end]

def run(args):
    subprocess.run([str(x) for x in args],check=True)

def compile_all(tree, tool, sdk, work):
    src=tree/ANDROID
    names=defaultdict(set)
    sources=sorted(src.rglob('*.java'))
    for f in sources:
        for kind,name in re.findall(r'(?<!android\.)\bR\.(\w+)\.(\w+)',f.read_text()):
            names[kind].add(name)
    r=work/'R.java'
    r.write_text('package '+PKG+'; final class R {'+' '.join(
        'static final class '+kind+' {' + ''.join(
            f'static final int {n}={i};' for i,n in enumerate(sorted(keys),1))+'}'
        for kind,keys in sorted(names.items()))+'}\n')
    classes=work/'classes'
    classes.mkdir()
    run([*tool,'-source','8','-target','8','-nowarn','-classpath',sdk,'-d',classes,*sources,r])
    print(f'{len(sources)} real Android Java sources compiled against SDK 36 (synthetic R IDs)',flush=True)

def behavioral(tree, original, work):
    qa=(tree/SRC/'StarlingActivity.java').read_text()
    qa_p=(tree/SRC/'UpdateProvider.java').read_text()
    old=(original/SRC/'StarlingActivity.java').read_text()
    old_p=(original/SRC/'UpdateProvider.java').read_text()
    harness = """
import java.io.*;
import java.util.*;
import static java.util.Arrays.asList;
import java.nio.file.*;
public class Isolation {
  static int checks=0;
  static class Build { static class VERSION { static int SDK_INT; } }
  static class PackageManager { static final int PERMISSION_GRANTED=0; }
  static class Manifest { static class permission { static final String WRITE_EXTERNAL_STORAGE="write"; } }
  static class Environment {
    static boolean granted;
    static File external;
    static int probes;
    static boolean isExternalStorageManager() {probes++; return granted;}
    static File getExternalStorageDirectory() {probes++; return external;}
  }
  static class Context {
    final String pkg;
    final File files;
    Context(String p, File f) {pkg=p;files=f;}
    String getPackageName() {return pkg;}
    File getFilesDir() {return files;}
    int checkSelfPermission(String perm) {Environment.probes++; return Environment.granted?0:-1;}
  }
  static class Uri {
    final List<String> pieces;
    Uri(String ... p) {pieces=asList(p);}
    String getLastPathSegment() {return pieces.isEmpty()?null:pieces.get(pieces.size()-1);}
    List<String> getPathSegments() {return pieces;}
  }
  static class StarlingActivity { @SHARED@ }
  static class PreviousActivity { @PREVIOUS@ }
  static class Updates {
    Context c;
    Updates(Context c) {this.c=c;}
    Context getContext() {return c;}
    @UPDATES@
  }
  static class PreviousUpdates {
    Context c;
    PreviousUpdates(Context c) {this.c=c;}
    Context getContext() {return c;}
    @PREVIOUS_UPDATES@
  }
  static void check(boolean b) {
    ++checks;
    if (!b) throw new AssertionError("policy assertion "+checks);
  }
  public static void main(String[] args) throws Exception {
    File t = new File(args[0]);
    Environment.external = new File(t, "shared");
    Environment.external.mkdir();
    String pkg="io.github.juanluci.starling";
    File testData=new File(t,"test-data"); testData.mkdir();
    File releaseData=new File(t,"release-data"); releaseData.mkdir();
    Context test=new Context(pkg+".renderqa",testData);
    Context release=new Context(pkg,releaseData);
    for (String folder: asList("Starling","StarlingDev","StarlingPreview","Sunrise")) {
      File target = new File(Environment.external,folder);
      target.mkdir();
      Files.write(new File(target,"options.txt").toPath(),new byte[]{9,4,0});
    }
    for (int sdk: new int[]{26,27,29,30,32,33,35,36,37}) {
      Build.VERSION.SDK_INT=sdk;
      for (boolean granted: new boolean[]{true,false}) {
        Environment.granted=granted;
        Environment.probes=0;
        check(StarlingActivity.sharedFolder(test)==null);
        check(Environment.probes==0);
        check(GameFolder.choose(testData,StarlingActivity.sharedFolder(test)).root().equals(testData));
        check(PreviousActivity.sharedFolder(test)==null || granted && PreviousActivity.sharedFolder(test).endsWith("/Starling"));
        for (String suffix: asList("",".dev",".preview")) {
          Context c=new Context(pkg+suffix,releaseData);
          check(Objects.equals(StarlingActivity.sharedFolder(c),PreviousActivity.sharedFolder(c)));
          check(!StarlingActivity.renderQa(c));
        }
      }
    }
    check(StarlingActivity.renderQa(test));
    String filename="fixture.apk";
    Uri update=new Uri(filename);
    Uri report=new Uri("diagnostics","starling-diagnostics-123.zip");
    for (File root: asList(testData,releaseData)) {
      File logs=new File(root,"performance");
      File drops=new File(root,"updates");
      logs.mkdir();
      drops.mkdir();
      Files.write(new File(logs,report.getLastPathSegment()).toPath(),new byte[]{1,2});
      Files.write(new File(drops,update.getLastPathSegment()).toPath(),new byte[]{3,4});
    }
    try {new Updates(test).file(update);throw new AssertionError("QA allowed update");}
    catch (FileNotFoundException expected) {checks++;}
    check(new PreviousUpdates(test).file(update).getParentFile().getParentFile().equals(testData));
    check(new Updates(test).file(report).getParentFile().getParentFile().equals(testData));
    check(new Updates(release).file(report).equals(new PreviousUpdates(release).file(report)));
    check(new Updates(release).file(update).equals(new PreviousUpdates(release).file(update)));
    for (String folder: asList("Starling","StarlingDev","StarlingPreview","Sunrise"))
      check(Arrays.equals(Files.readAllBytes(new File(Environment.external,folder+"/options.txt").toPath()),new byte[]{9,4,0}));
    System.out.println("Java isolation policy PASS: "+checks+" checks; SDK 26–37, real sharedFolder/GameFolder/UpdateProvider");
  }
}
"""
    replacements={
        '@SHARED@':grab(qa,'static boolean renderQa(')+'\n'+grab(qa,'static String sharedFolder('),
        '@PREVIOUS@':grab(old,'static String sharedFolder('),
        '@UPDATES@':grab(qa_p,'private File file('),
        '@PREVIOUS_UPDATES@':grab(old_p,'private File file(')}
    for k,v in replacements.items(): harness=harness.replace(k,v)
    f=work/'Isolation.java'
    f.write_text(harness)
    storage=work/'storage'
    storage.mkdir()
    game=work/'GameFolder.java'
    game.write_text((tree/SRC/'GameFolder.java').read_text().replace('package '+PKG+';\n','',1))
    # Java's source launcher compiles several sibling files on JDK 22+. On JDK 21 use the bundled compiler shim.
    print('Host checks use Java platform/context stand-ins; source policy is unchanged.',flush=True)
    return f,game,storage

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('frozen_base',type=Path)
    parser.add_argument('prepared_qa',type=Path)
    parser.add_argument('android_jar',type=Path)
    parser.add_argument('output',type=Path)
    parser.add_argument('--compiler-shim',type=Path)
    args=parser.parse_args()
    base,tree,sdk,work=(p.resolve() for p in (args.frozen_base,args.prepared_qa,args.android_jar,args.output))
    if shutil.which('javac'):
        tool=['javac']
    elif args.compiler_shim:
        tool=['java','--add-modules','jdk.compiler',str(args.compiler_shim.resolve())]
    else:
        parser.error('javac or --compiler-shim required')
    assert not work.exists()
    work.mkdir(parents=True)
    with sdk.open('rb') as f:
        print('SDK 36 android.jar:',hashlib.file_digest(f,'sha256').hexdigest(),flush=True)
    compile_all(tree,tool,sdk,work)
    source,game,storage = behavioral(tree,base,work)
    run([*tool,'-d',work,source,game])
    run(['java','-cp',work,'Isolation',storage])

if __name__ == '__main__': main()
