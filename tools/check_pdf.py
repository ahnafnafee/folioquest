"""Optional engine-level reference check. Requires pypdfium2 5.13.0."""
from pathlib import Path
import ctypes as c
import sys
import pypdfium2.raw as pdf
base=Path(__file__).resolve().parents[1]
def probe(path,pw=b''):
    data=path.read_bytes()
    doc=pdf.FPDF_LoadMemDocument64(data,len(data),pw)
    if not doc:
        return pdf.FPDF_GetLastError()
    values=[]
    for i in range(pdf.FPDF_GetPageCount(doc)):
        page=pdf.FPDF_LoadPage(doc,i)
        assert page
        w,h=pdf.FPDF_GetPageWidth(page),pdf.FPDF_GetPageHeight(page)
        text=pdf.FPDFText_LoadPage(page)
        args=(text,0.,h,w,0.)
        n=pdf.FPDFText_GetBoundedText(*args,None,0)
        buf=(c.c_uint16*(n+1))()
        used=pdf.FPDFText_GetBoundedText(*args,buf,n+1)
        assert 0<=used<=n+1
        values.append(bytes(buf)[:2*used].decode('utf-16-le',errors='replace').rstrip('\0'))
        pdf.FPDFText_ClosePage(text)
        scale=min(1900/w,3000/h)
        x,y=round(w*scale),round(h*scale)
        bmp=pdf.FPDFBitmap_Create(x,y,0)
        assert bmp
        pdf.FPDFBitmap_FillRect(bmp,0,0,x,y,0xffffffff)
        pdf.FPDF_RenderPageBitmap(bmp,page,0,0,x,y,0,1)
        assert pdf.FPDFBitmap_GetStride(bmp)>=4*x
        assert pdf.FPDFBitmap_GetBuffer(bmp)
        pdf.FPDFBitmap_Destroy(bmp)
        pdf.FPDF_ClosePage(page)
    pdf.FPDF_CloseDocument(doc)
    return values
if __name__=='__main__':
    l=probe(base/'tests/layout.pdf')
    assert len(l)==3 and l[0].index('LEFT COLUMN')<l[0].index('RIGHT COLUMN')
    assert not l[1].strip() and 'FINAL PAGE' in l[2]
    assert probe(base/'tests/locked.pdf')==4
    assert 'Protected test' in probe(base/'tests/locked.pdf',b'paper')[0]
    print('Engine checks passed for layout, image-only page and password fixture')
    for arg in sys.argv[1:]:
        texts=probe(Path(arg))
        print(len(texts),'pages rendered,',sum(len(x) for x in texts),'text characters')
        if len(texts)==20:
            for term in ['81.07%', '82.5%', '34.6', '74.8%', '10.2196/101438']:
                assert term in ''.join(texts),term
            print('Five article markers found')
