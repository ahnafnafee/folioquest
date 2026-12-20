"""Check PDFs on a disposable Android emulator without uploading document data.

Run python Android/tests/corpus_android.py target/corpus/manifest.json.
The input is a JSON list with id, path, pages and sha256 per PDF. Use --resume
to reuse completed rows after an interruption. Reports live in Android/build/corpus.
"""
import argparse
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import time

ANDROID=Path(__file__).resolve().parents[1]
BASE=ANDROID.parent
OUT=ANDROID/'build'/('corpus-subset' if os.environ.get('FOLIO_CORPUS_SUBSET') else 'corpus')
PROJECT=OUT/'app'
PACKAGE='app.folioquest.reader.corpustest'
SERIAL=os.environ.get('FOLIO_CORPUS_DEVICE','emulator-5554')
SESSION='folio-corpus-android'
SDK=Path(os.environ['ANDROID_HOME'])
ADB=[str(SDK/'platform-tools'/'adb'),'-s',SERIAL]
DEVICE=[shutil.which('agent-device.cmd') or 'agent-device']


def device(*args):
    subprocess.run([*DEVICE,*args,'--platform','android','--serial',SERIAL,'--session',SESSION],
                   cwd=BASE,check=True,timeout=65)


def adb(*args,**kw):
    return subprocess.check_output([*ADB,*args],timeout=45,**kw)


def build():
    source=PROJECT/'src'
    source.mkdir(parents=True,exist_ok=True)
    for path in [ANDROID/'tests'/'CorpusProbe.java',ANDROID/'src'/'Passages.java',ANDROID/'src'/'PageQuality.java',ANDROID/'src'/'Figures.java']:
        shutil.copy2(path,source)
    for name in ['settings.gradle','gradle.properties']:
        shutil.copy2(ANDROID/name,PROJECT)
    (PROJECT/'build.gradle').write_text((ANDROID/'build.gradle').read_text().splitlines()[0]+"""
android {
    namespace 'app.folioquest.reader'
    compileSdk 36
    defaultConfig {
        applicationId 'app.folioquest.reader.corpustest'
        minSdk 35
        targetSdk 36
        versionCode 1
    }
    sourceSets.main {
        manifest.srcFile 'AndroidManifest.xml'
        java.srcDirs = ['src']
    }
}
""")
    (PROJECT/'AndroidManifest.xml').write_text("""<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application android:allowBackup="false" android:label="FolioQuest PDF tests" android:hardwareAccelerated="false">
        <activity android:name=".CorpusProbe" android:exported="true" android:excludeFromRecents="true"
                  android:theme="@android:style/Theme.Material.Light.NoActionBar">
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
            </intent-filter>
        </activity>
        <service android:name=".CorpusProbe$Second" android:process=":second" android:exported="false"/>
        <service android:name=".CorpusProbe$Third" android:process=":third" android:exported="false"/>
    </application>
</manifest>
""")
    gradle=ANDROID/('gradlew.bat' if os.name=='nt' else 'gradlew')
    subprocess.run([str(gradle),'--offline','--console=plain','assembleDebug'],cwd=PROJECT,check=True)
    return next((PROJECT/'build/outputs/apk/debug').glob('*.apk'))


def send(rows):
    # run-as writes only inside the test APK sandbox. A tar marker follows
    # each complete PDF, so workers can start before the batch finishes.
    with subprocess.Popen([*ADB,'exec-in','run-as',PACKAGE,'tar','-C','files','-xf','-'],
                          stdin=subprocess.PIPE) as proc:
        with tarfile.open(fileobj=proc.stdin,mode='w|',bufsize=1024**2) as archive:
            for record in rows:
                name='%06d'%record['id']
                with open(record['path'],'rb') as pdf:
                    if hashlib.file_digest(pdf,'sha256').hexdigest()!=record['sha256'].lower():
                        raise ValueError('File changed since manifest creation: ID '+str(record['id']))
                    pdf.seek(0)
                    info=tarfile.TarInfo(name+'.pdf')
                    info.size=os.fstat(pdf.fileno()).st_size
                    archive.addfile(info,pdf)
                archive.addfile(tarfile.TarInfo(name+'.ready'))
        proc.stdin.close()
        if proc.wait(timeout=20):
            raise RuntimeError('ADB transfer failed')


def collect(completed):
    names=adb('exec-out','run-as',PACKAGE,'ls','files').decode().split()
    ready=[n for n in names if n.endswith('.json') and n[:-5].isdigit() and int(n[:-5]) not in completed]
    if not ready:return []
    records=[]
    for offset in range(0,len(ready),64):
        result=adb('exec-out','run-as',PACKAGE,'tar','-C','files','-cf','-',*ready[offset:offset+64])
        with tarfile.open(fileobj=io.BytesIO(result)) as tar:
            records.extend(json.load(tar.extractfile(item)) for item in tar if item.isfile())
    return records


def report(done,expected,start):
    totals={k:sum(r[k] for r in done.values()) for k in
            ['pages','rendered','extracted','parsed','empty','characters','passages','links',
             'figurePages','captionPages','descriptionPages','labelsChecked',
             'labelsWithCaption','labelsWithDescription']}
    totals.update(pdfs=len(done),expectedPdfs=len(expected),
                  blankPages=sum(len(r['blankPages']) for r in done.values()),
                  verifiedHashes=sum(r['sha256']==expected[i]['sha256'].lower() for i,r in done.items()),
                  expectedPages=sum(item['pages'] for item in expected.values()),
                  elapsed=round(time.monotonic()-start),
                  errors=sum(len(r['errors']) for r in done.values()),
                  failures=[i for i,r in done.items() if r['errors'] or r['sha256']!=expected[i]['sha256'].lower() or
                            expected[i]['pages']!=r['pages'] or r['pages']!=r['rendered'] or
                            r['pages']!=r['parsed']])
    temporary=OUT/'summary.tmp'
    temporary.write_text(json.dumps(totals,indent=2))
    temporary.replace(OUT/'summary.json')
    print(json.dumps(totals),flush=True)
    return totals


def run(rows,resume=False):
    start=time.monotonic()
    expected={r['id']:r for r in rows}
    log=OUT/'results.jsonl'
    done={}
    if resume and log.exists():
        for line in log.read_text().splitlines():
            r=json.loads(line)
            if r['id'] in expected and 'quality' in r and r['sha256']==expected[r['id']]['sha256'].lower():done[r['id']]=r
    log.write_text(''.join(json.dumps(r)+'\n' for r in done.values()),encoding='utf8')
    waiting=[r for r in rows if r['id'] not in done]
    inflight={}
    last=time.monotonic()
    while waiting or inflight:
        batch=[]
        used=sum(inflight.values())
        while waiting and len(inflight)<25 and used<115*1024**2:
            r=waiting.pop(0)
            size=os.path.getsize(r['path'])
            batch.append(r);inflight[r['id']]=size
            used+=size
        if batch:
            send(batch)
            if not done:print('Queued',len(batch),'private copies',flush=True)
        updates=collect(done)
        if updates:
            with log.open('a',encoding='utf8') as f:
                for r in updates:
                    i=r['id']
                    if i not in expected:continue
                    inflight.pop(i,None)
                    f.write(json.dumps(r)+'\n')
                    done[i]=r
            last=time.monotonic()
            report(done,expected,start)
        elif time.monotonic()-last>100:
            raise RuntimeError('No progress for 100 s. Incomplete IDs '+str(list(inflight)))
        if inflight:time.sleep(1.5)
    return report(done,expected,start)


def clean(direct):
    try:
        if not direct:
            device('close')
    finally:
        # Uninstall only this isolated, non-shipping QA package and its private data.
        adb('uninstall',PACKAGE)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('manifest',type=Path)
    parser.add_argument('--resume',action='store_true')
    parser.add_argument('--adb-harness',action='store_true',
                        help='Use direct ADB for test installation and startup if the agent-device daemon is unavailable.')
    args=parser.parse_args()
    rows=json.loads(args.manifest.read_text(encoding='utf-8-sig'))
    if not SERIAL.startswith('emulator-'):
        parser.error('Use a test emulator.')
    if not rows or any(type(r['id']) is not int or r['id']<1 for r in rows) or len(set(r['id'] for r in rows))!=len(rows):
        parser.error('Expected nonempty manifest with unique numeric IDs.')
    if PACKAGE in adb('shell','pm','list','packages',PACKAGE).decode():
        parser.error('The test package is already present. Check that no other run is active.')
    apk=str(build())
    if args.adb_harness:
        adb('install',apk)
    else:
        device('install',apk)
    try:
        if args.adb_harness:
            adb('shell','am','start','-W','-n',PACKAGE+'/app.folioquest.reader.CorpusProbe')
        else:
            device('open',PACKAGE,'--no-test-ime')
        adb('shell','run-as',PACKAGE,'mkdir','-p','files')
        totals=run(rows,args.resume)
        if totals['failures'] or totals['pdfs']!=totals['expectedPdfs']:
            raise SystemExit('Android corpus failures. Inspect Android/build/corpus/summary.json.')
    finally:
        clean(args.adb_harness)
