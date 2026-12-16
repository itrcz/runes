// Извлечение CHR для iNES NROM. Цвета демонстрационные: настоящую палитру
// игра выбирает во время работы, в графическом банке лежат только индексы.
#import <AppKit/AppKit.h>

static const uint8_t *chr;
static const unsigned colors[]={0x90aaff,0xb53208,0x884800,0xffb548};

static int pixel(int tile,int x,int y) {
    int i=tile*16+y;
    return (chr[i]>>(7-x)&1)+2*(chr[i+8]>>(7-x)&1);
}

static void save(NSString *name,int w,int h,int scale,int(^color)(int,int)) {
    w*=scale;
    h*=scale;
    NSBitmapImageRep *b=[[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL
        pixelsWide:w pixelsHigh:h bitsPerSample:8 samplesPerPixel:3 hasAlpha:NO
        isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:w*3 bitsPerPixel:24];
    for(int y=0;y<h;y++) for(int x=0;x<w;x++){
        int rgb=color(x/scale,y/scale);
        for(int k=0;k<3;k++) b.bitmapData[3*(y*w+x)+k]=rgb>>(16-k*8);
    }
    NSData *png=[b representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
    if(![png writeToFile:name atomically:YES])exit(1);
}

int main(int argc,char **argv){@autoreleasepool{
    if(argc!=2)return 1;
    NSData *data __attribute__((objc_precise_lifetime)) =
        [NSData dataWithContentsOfFile:[NSString stringWithUTF8String:argv[1]]];
    const uint8_t *rom=data.bytes;
    if(data.length<16 || memcmp(rom,"NES\x1a",4) || (rom[4]!=1 && rom[4]!=2)
       || rom[5]!=1 || (rom[6]&0xfe) || rom[7] || data.length<16+rom[4]*16384+8192){
        fprintf(stderr,"Ожидается картридж iNES NROM с 8 КиБ CHR ROM\n");
        return 1;
    }
    chr=rom+16+rom[4]*16384;
    save(@"chr.png",128,256,4,^int(int x,int y){
        return colors[pixel(y/8*16+x/8,x%8,y%8)];
    });
    for(int i=0;i<512;i++) @autoreleasepool {
        save([NSString stringWithFormat:@"tiles/%03X.png",i],8,8,1,^int(int x,int y){
            return colors[pixel(i,x,y)];
        });
    }
    // Дальше идут рецепты конкретного картриджа, а не стандарт NES.
    if(rom[4]!=2 || memcmp(rom+16+0x6e7b,"\x32\x33\x34\x35",4))return 0;
    static int sets[][4]={
        {0x3a,0x37,0x4f,0x14f},{0x32,0x33,0x34,0x35},{0x36,0x37,0x38,0x39},
        {0x3a,0x37,0x3b,0x3c},{0x32,0x41,0x42,0x43},{0x9e,0x19e,0x9f,0x19f},
        {0x70,0x71,0x72,0x73},{0x76,0x77,0x78,0x79},{0x1a5,0x1a6,0x1a7,0x1a8}};
    save(@"poses.png",60,60,12,^int(int x,int y){
        int k=y/20*3+x/20;
        x=x%20-2;y=y%20-2;
        if(x<0||x>=16||y<0||y>=16)return colors[0];
        int t=sets[k][y/8*2+x/8];
        int c=pixel(k==8?t:t&255,t>255&&k!=8?7-x%8:x%8,y%8);
        return c==3&&k>=6?0xffebce:colors[c];
    });
    static int poses[]={6,0,1,2,5,4};
    save(@"big.png",120,80,8,^int(int x,int y){
        int k=y/40*3+x/40;
        x=x%40-12;y=y%40-4;
        if(x<0||x>=16||y<0||y>=32)return colors[0];
        int t=rom[16+0x6e17+poses[k]*8+y/8*2+x/8];
        return colors[pixel(t,x%8,y%8)];
    });
    return 0;
}}
