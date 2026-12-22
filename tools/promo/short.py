# Seek promo Short #1 ("This browser is only 9 MB"): 1080x1920, 30 s, silent.
#   python tools/promo/short.py render out.mp4      (needs Pillow and ffmpeg)
#   python tools/promo/short.py still 2.4 5.5       (stills next to this file)
# Music and the final export happen in FilmCraft (see tools/promo/README.md).
import os, sys, subprocess
from PIL import Image, ImageDraw, ImageFont, ImageFilter
W,H,FPS=1080,1920,30
HERE=os.path.dirname(os.path.abspath(__file__))
ART=os.path.join(HERE,'art')+os.sep
SHOTS=os.path.join(HERE,'..','..','assets','shots')+os.sep
MINT=(62,230,168); GREY=(120,120,128); WHITE=(255,255,255)
def F(size,w='Bold'):
    for p in (f'/usr/share/fonts/opentype/inter/InterDisplay-{w}.otf', os.path.join(HERE,'fonts',f'InterDisplay-{w}.otf'),
              {'Bold':'C:/Windows/Fonts/segoeuib.ttf','Medium':'C:/Windows/Fonts/segoeuisl.ttf'}.get(w,'C:/Windows/Fonts/segoeui.ttf')):
        if os.path.exists(p): return ImageFont.truetype(p,size)
    return ImageFont.load_default()
arrow=Image.open(ART+'arrow-white.png').convert('RGBA')
word=Image.open(ART+'wordmark-white.png').convert('RGBA')
lock=Image.open(ART+'horizontal-white.png').convert('RGBA')
def ease(t): t=max(0,min(1,t)); return 1-(1-t)**3
def fade(t,a,b): return ease((t-a)/(b-a))
def alpha(im,a):
    if a>=1: return im
    im=im.copy(); im.putalpha(im.getchannel('A').point(lambda v:int(v*a))); return im
def text(img,s,y,size,col=WHITE,a=1.0,w='Bold',dy=0):
    if a<=0: return
    f=F(size,w); l=Image.new('RGBA',(W,size*2),(0,0,0,0)); d=ImageDraw.Draw(l)
    tw=d.textlength(s,font=f); d.text(((W-tw)/2,size*0.3),s,font=f,fill=col+(255,))
    img.alpha_composite(alpha(l,a),(0,int(y+dy*(1-a))))
def rounded(path,width):
    im=Image.open(path).convert('RGBA'); h=int(im.height*width/im.width)
    im=im.resize((width,h),Image.LANCZOS); m=Image.new('L',im.size,0)
    ImageDraw.Draw(m).rounded_rectangle((0,0,width-1,h-1),28,fill=255); im.putalpha(m); return im
# glow background drawn once (quarter size)
g=Image.new('RGB',(W//4,H//4),(0,0,0)); ImageDraw.Draw(g).ellipse((20,170,250,400),fill=(14,60,46))
BG=g.filter(ImageFilter.GaussianBlur(40)).resize((W,H),Image.BILINEAR).convert('RGBA')
shots=[('dark-command-bar.png','One bar for everything','Search, tabs and actions in one place'),
       ('dark-split.png','Two sites side by side','Split view, built in'),
       ('dark-side.png','Tabs on the side','or on top. Your call.'),
       ('dark-island.png','Island mode','A floating bar. All page, no clutter.'),
       ('dark-groups.png','Folders and spaces','Keep work and fun apart')]
SH=[rounded(SHOTS+s[0],1000) for s in shots]
SEG=2.6; S4=10.0; S5=S4+SEG*len(shots); END=S5+3.0; TOTAL=END+4.0
def frame(t):
    img=BG.copy(); d=ImageDraw.Draw(img)
    if t<3.2:  # arrow flies in, wordmark appears
        p=ease(t/1.1); s=int(160+260*p)
        a=arrow.resize((s,s),Image.LANCZOS)
        x=int(-300+(W/2-s/2+300)*p); y=int(1500+(620-s/2-1500)*p)
        if t>2.6: y-=int(1400*((t-2.6)/0.6)**2); x+=int(900*((t-2.6)/0.6)**2)
        img.alpha_composite(a,(x,y))
        wa=fade(t,1.0,1.6)
        if wa>0: img.alpha_composite(alpha(word,wa),((W-word.width)//2,900))
        text(img,'A new browser for Windows',1240,54,GREY,fade(t,1.5,2.1),'Medium',30)
    elif t<6.6:  # disk size
        u=t-3.2
        text(img,'How much space',520,84,WHITE,fade(u,0,.4),'Bold',30)
        text(img,'does your browser take?',620,84,WHITE,fade(u,.1,.5),'Bold',30)
        for i,(name,mb,col) in enumerate([('Chrome',525,GREY),('Seek',9,MINT)]):
            a=fade(u,.8+i*.7,1.3+i*.7); y=900+i*260
            text(img,name,y,60,WHITE,a,'Medium')
            if a>0:
                bw=int(860*mb/525*ease((u-.8-i*.7)/1.0)); bw=max(bw,22)
                d.rounded_rectangle((110,y+110,110+bw,y+150),20,fill=col)
                d.text((110 if mb<100 else 110+bw-220,y+165),f'{mb} MB',font=F(52),fill=col)
        text(img,'Installer: 3.3 MB',1520,48,GREY,fade(u,2.3,2.8),'Medium')
    elif t<S4:  # RAM
        u=t-6.6
        text(img,'Less RAM',520,110,WHITE,fade(u,0,.4),'Bold',30)
        text(img,'10 tabs open',660,54,GREY,fade(u,.2,.6),'Medium')
        rows=[('Brave',2068,GREY),('Chrome',2028,GREY),('Seek',1645,MINT)]
        for i,(name,mb,col) in enumerate(rows):
            a=fade(u,.5+i*.35,.9+i*.35); y=820+i*220
            text(img,name,y,54,WHITE,a,'Medium')
            if a>0:
                bw=int(860*mb/2068*ease((u-.5-i*.35)/.9))
                d.rounded_rectangle((110,y+100,110+max(bw,22),y+140),20,fill=col)
                if bw>200: d.text((110+bw-230,y+150),f'{mb:,} MB',font=F(44),fill=col)
        text(img,'Measured on a Windows 11 PC, Dec 2026',1560,36,GREY,fade(u,1.6,2.0),'Regular')
    elif t<S5:  # screenshots
        i=int((t-S4)//SEG); u=t-S4-i*SEG; title,sub=shots[i][1],shots[i][2]
        a=min(fade(u,0,.35),1-fade(u,SEG-.3,SEG))
        text(img,title,520,88,WHITE,a,'Bold',30); text(img,sub,640,48,GREY,a,'Medium',30)
        im=SH[i]; z=1+0.06*u/SEG; im2=im.resize((int(im.width*z),int(im.height*z)),Image.BILINEAR)
        img.alpha_composite(alpha(im2,a),((W-im2.width)//2,int(1180-im2.height/2+40*(1-a))))
    elif t<END:  # import
        u=t-S5
        text(img,'Switching is easy',700,92,WHITE,fade(u,0,.4),'Bold',30)
        text(img,'Bring your tabs, passwords',860,56,GREY,fade(u,.3,.7),'Medium',30)
        text(img,'and bookmarks from Chrome',940,56,GREY,fade(u,.4,.8),'Medium',30)
        text(img,'in one click.',1020,56,MINT,fade(u,.6,1.0),'Medium',30)
    else:  # end card
        u=t-END; a=fade(u,0,.6); s=ease(u/.8)
        l2=lock.resize((int(lock.width*1.0),int(lock.height*1.0)),Image.LANCZOS)
        img.alpha_composite(alpha(l2,a),((W-l2.width)//2,int(760+40*(1-s))))
        f=F(64,'Medium'); s1='Browse your way'; tw=d.textlength(s1+'.',font=f)
        ta=fade(u,.6,1.1)
        if ta>0:
            l=Image.new('RGBA',(W,140),(0,0,0,0)); dd=ImageDraw.Draw(l); x=(W-tw)/2
            dd.text((x,20),s1,font=f,fill=WHITE); dd.text((x+dd.textlength(s1,font=f),20),'.',font=f,fill=MINT)
            img.alpha_composite(alpha(l,ta),(0,1060))
        text(img,'Free for Windows',1300,50,GREY,fade(u,1.2,1.6),'Medium')
        text(img,'Link in description',1370,50,GREY,fade(u,1.4,1.8),'Medium')
    return img.convert('RGB')
if __name__=='__main__':
    if sys.argv[1]=='still':
        for ts in sys.argv[2:]: frame(float(ts)).save(os.path.join(HERE,f'still_{ts}.jpg'),quality=85)
    else:
        n=int(TOTAL*FPS)
        p=subprocess.Popen(['ffmpeg','-y','-loglevel','error','-f','rawvideo','-pix_fmt','rgb24','-s',f'{W}x{H}','-r',str(FPS),'-i','-',
          '-f','lavfi','-t',str(TOTAL),'-i','anullsrc=r=48000:cl=stereo','-shortest',
          '-c:v','libx264','-preset','medium','-crf','18','-pix_fmt','yuv420p','-c:a','aac','-movflags','+faststart',sys.argv[2]],stdin=subprocess.PIPE)
        for k in range(n): p.stdin.write(frame(k/FPS).tobytes())
        p.stdin.close(); p.wait(); print('frames',n,'secs',TOTAL)
