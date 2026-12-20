"""Run with Python and Pillow from a Windows Android SDK host."""
from pathlib import Path
import io, shutil, subprocess, sys, tarfile
from PIL import Image, ImageDraw

android=Path(__file__).resolve().parents[1]
out=android/'build'/'matrix'
out.mkdir(parents=True,exist_ok=True)
project=out/'app'
project.mkdir(exist_ok=True)
serial=sys.argv[1] if len(sys.argv)>1 else 'emulator-5554'
package='app.folioquest.reader.matrix'
def run(*cmd):
    subprocess.run(cmd,cwd=android.parent if cmd[0]=='agent-device.cmd' else project,check=True)
def device(*cmd):
    run('agent-device.cmd',*cmd,'--platform','android','--serial',serial,'--session','folio-pixel-check')
for name in ['res','src']:
    shutil.copytree(android/name,project/name,dirs_exist_ok=True)
shutil.copy(android/'tests/MatrixReader.java',project/'src')
if '--counters' in sys.argv:
    fixture=project/'src/MatrixReader.java'
    fixture.write_text(fixture.read_text(encoding='utf8').replace('COUNTERS_ONLY=false','COUNTERS_ONLY=true'),encoding='utf8')
for name in ['settings.gradle','gradle.properties','build.gradle','AndroidManifest.xml']:
    source=(android/name).read_text()
    source=source.replace('android:label="FolioQuest"','android:label="Reader QA"')
    source=source.replace('applicationId "app.folioquest.reader"',f'applicationId "{package}"').replace('.Reader"','.MatrixReader"')
    source=source.replace("'../assets'",repr((android.parent/'assets').as_posix())).replace("assets.srcDirs = [","assets.srcDirs = ['assets',")
    for path in ('../LICENSE','rune','../target/android-rune'):
        source=source.replace(f"file('{path}')",f"file('{(android/path).resolve().as_posix()}')")
    source=source.replace("'../LICENSE'",repr((android.parent/'LICENSE').as_posix()))
    (project/name).write_text(source)
reader=project/'src/Reader.java'
launcher=project/'src/Launcher.java'
launcher.write_text(launcher.read_text(encoding='utf8').replace('this,Reader.class','this,MatrixReader.class').replace('setLabel("FolioQuest")','setLabel("Reader QA")'),encoding='utf8')
ask=project/'src/Ask.java'
ask.write_text(ask.read_text(encoding='utf8').replace('dialog=new Dialog(r);','dialog=r.menuWindow=new Dialog(r);'),encoding='utf8')
reader.write_text(reader.read_text().replace('public final class Reader extends Activity {','public class Reader extends Activity { Dialog menuWindow;').replace('Dialog dialog=new Dialog(this);','Dialog dialog=menuWindow=new Dialog(this);'))
samples=project/'assets/samples'
reader.write_text(reader.read_text().replace('Dialog picker=new Dialog(this);','Dialog picker=menuWindow=new Dialog(this);'))
reader.write_text(reader.read_text().replace('new Lightbox(this,bitmap,n+1).show()', '(menuWindow=new Lightbox(this,bitmap,n+1)).show()'))
samples.mkdir(parents=True,exist_ok=True)
for name in ('01-prose','02-columns','03-equations','04-figures','05-scan','06-links','07-landscape','08-mixed'):
    shutil.copy(android.parent/'target'/'papers'/(name+'.pdf'),samples)
run(str(android/'gradlew.bat'),'--offline','--console=plain','assembleDebug')
device('install',str(next((project/'build/outputs/apk/debug').glob('*.apk'))))
device('open',package,'--relaunch','--no-test-ime')
device('wait','text','Matrix complete','180000')
raw=subprocess.check_output(['adb','-s',serial,'exec-out','run-as',package,'tar','-cf','-','files/evidence'])
with tarfile.open(fileobj=io.BytesIO(raw)) as t:
    for item in t:
        if '--counters' in sys.argv and Path(item.name).name!='counters.png':continue
        if item.isfile(): (out/Path(item.name).name).write_bytes(t.extractfile(item).read())
if '--counters' in sys.argv: sys.exit(0)
log=(out/'log.txt').read_text(encoding='utf8')
print(log[:1400])
failures=[row for row in log.splitlines() if row.startswith(('MISSING','TIMEOUT'))]
if failures: raise RuntimeError('\n'.join(failures))
for name,files in [('themes',sorted(out.glob('theme-*.png'))+sorted(out.glob('dark-*.png'))),('contact', sorted(out.glob('0*.png'))),('interactions',[out/(p+'.png') for p in 'menu source source-next source-back part next resume back scrolled text scan previous'.split()])]:
    sheet=Image.new('RGB',(6*202,((len(files)+5)//6)*468),'#ffffff')
    draw=ImageDraw.Draw(sheet)
    for index,f in enumerate(files):
        shot=Image.open(f);shot.thumbnail((196,438))
        x=index%6*202;y=index//6*468
        sheet.paste(shot,(x,y+22));draw.text((x+6,y+4),f.stem,fill='#21523c')
    sheet.save(out/(name+'.png'))
