"""Check that every palette has one adaptive icon and a matching launcher alias."""
import re
from pathlib import Path
from xml.etree import ElementTree as xml

android=Path(__file__).resolve().parents[1]
a='{http://schemas.android.com/apk/res/android}'
app=xml.parse(android/'AndroidManifest.xml').find('application')
activities={v.get(a+'name'):v for v in app.findall('activity')}
assert activities['.Reader'].get(a+'exported')=='true'
assert activities['.Reader'].find('intent-filter/data').get(a+'mimeType')=='application/pdf'
assert activities['.Launcher'].get(a+'excludeFromRecents')=='true'
assert not app.findall('activity/intent-filter/category/[@'+a+'name="android.intent.category.LAUNCHER"]')
aliases={v.get(a+'name'):v for v in app.findall('activity-alias')}
assert [n for n,v in aliases.items() if v.get(a+'enabled')!='false']==['.LauncherBlueLight']
assert app.get(a+'icon')=='@mipmap/launcher_blue_light'
colors={v.get('name'):v.text for v in xml.parse(android/'res/values/launcher_colors.xml').getroot()}
themes=re.findall(r'new Palette\("([^"]+)"((?:,0xff[\da-f]{6}){7})\)',(android/'src/Palette.java').read_text())
assert len(aliases)==len(themes)>1
for name,raw in themes:
    _,surface,_,_,accent,_,tint=re.findall('0xff([a-f0-9]{6})',raw)
    alias=aliases['.Launcher'+name.replace(' ','')]
    assert alias.get(a+'targetActivity')=='.Launcher'
    assert alias.get(a+'exported')=='true'
    assert alias.find('intent-filter/action').get(a+'name')=='android.intent.action.MAIN'
    assert alias.find('intent-filter/category').get(a+'name')=='android.intent.category.LAUNCHER'
    icon=alias.get(a+'icon').split('/')[1]
    doc=xml.parse(android/'res/mipmap-anydpi-v26'/(icon+'.xml'))
    assert doc.find('background').get(a+'drawable')=='@color/'+icon
    assert colors[icon]=='#'+accent
    pages=doc.findall('foreground/vector/group/path')
    if name=='Blue Light':
        mark=xml.parse(android.parent/'assets/folioquest.svg').getroot()
        assert colors[icon]==mark[0].get('fill')
        assert [(v.get(a+'fillColor'),v.get(a+'pathData')) for v in pages]==[
            (v.get('fill'),v.get('d')) for v in list(mark)[1:]]
    else:
        assert [v.get(a+'fillColor') for v in pages[:3]]==['#'+surface,'#'+tint,'#'+accent]
print(len(themes),'adaptive launchers checked')
