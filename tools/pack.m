// Нарезка пяти листов 3×3. Запуск из папки .hd, без аргументов для
// первичной нарезки, с --build для сборки из отредактированных PNG.
#import <AppKit/AppKit.h>
static NSArray *names;
static NSBitmapImageRep *bitmap(NSString *path) {
    NSBitmapImageRep *image=(NSBitmapImageRep *)[NSBitmapImageRep imageRepWithContentsOfFile:path];
    if(!image){NSLog(@"Ошибка чтения %@",path); exit(1);}
    return image;
}
static void render(CGImageRef image, uint32_t *p, int w, int h) {
    CGColorSpaceRef space=CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    CGContextRef ctx=CGBitmapContextCreate(p,w,h,8,w*4,space,
        kCGBitmapByteOrder32Little|kCGImageAlphaPremultipliedFirst);
    CGContextSetInterpolationQuality(ctx,kCGInterpolationHigh);
    CGContextDrawImage(ctx,CGRectMake(0,0,w,h),image);
    CGContextRelease(ctx);
    CGColorSpaceRelease(space);
}
#import "type.h"
static NSString *file(int i){return [NSString stringWithFormat:@"png/%@.png",names[i]];}
static void slice(int sheet){
    NSBitmapImageRep *input=bitmap(@[@"source/world.png",@"source/actors.png",@"source/grown.png",@"source/items.png",@"source/fort.png"][sheet]);
    CGImageRef image=input.CGImage;
    int w=(int)input.pixelsWide,h=(int)input.pixelsHigh;
    uint32_t *pixels=calloc(w*h,4);
    render(image,pixels,w,h);
    for(int i=0;i<9;i++){
        int l=i%3*w/3,t=i/3*h/3,r=(i%3+1)*w/3,b=(i/3+1)*h/3;
        int x0=r,y0=b,x1=l,y1=t;
        for(int y=t;y<b;y++)for(int x=l;x<r;x++){
            if((pixels[y*w+x]>>24)<176)continue;
            x0=MIN(x0,x);x1=MAX(x1,x);y0=MIN(y0,y);y1=MAX(y1,y);
        }
        if(x1<x0||y1<y0)exit(2);
        printf("%d  %d %d -> %d %d\n",i+sheet*9,x0,y0,x1,y1);
        CGImageRef crop=CGImageCreateWithImageInRect(image,CGRectMake(x0,y0,x1-x0+1,y1-y0+1));
        NSBitmapImageRep *part=[[NSBitmapImageRep alloc]initWithCGImage:crop];
        NSData *png=[part representationUsingType:NSBitmapImageFileTypePNG properties:@{}];
        if(![png writeToFile:file(sheet*9+i) atomically:YES])exit(3);
        CGImageRelease(crop);
    }
    free(pixels);
}
int main(int argc,char**argv){@autoreleasepool{
    names=[@"ground bricks question pipe cloud bush hill step spent idle run1 run2 run3 jump fall enemy mushroom coin tall tall1 tall2 tall3 leap skid duck climb swim turtle1 turtle2 shell plant1 plant2 star flower fire wing fort pennant finial slate dungeon lantern banner smoke shard" componentsSeparatedByString:@" "];
    if(argc==1)for(int i=0;i<5;i++)slice(i);
    NSMutableData *atlas=[NSMutableData dataWithLength:(45*128*128+512*192+704*352+2*2048*960)*4];
    for(int i=0;i<45;i++){
        render(bitmap(file(i)).CGImage,(uint32_t*)atlas.mutableBytes+i*128*128,128,128);
    }
    // Убираем полупрозрачную дымку у контуров персонажей на тёмном фоне.
    uint32_t *sprites=atlas.mutableBytes;
    for(int i=9*128*128;i<36*128*128;i++) if((sprites[i]>>24)<120) sprites[i]=0;
    uint32_t *text=(uint32_t*)atlas.mutableBytes+45*128*128;
    fonts(text);
    render(bitmap(@"source/valley.png").CGImage,text+512*192+704*352,2048,960);
    render(bitmap(@"source/cave.png").CGImage,text+512*192+704*352+2048*960,2048,960);
    return [atlas writeToFile:@"atlas.bgra" atomically:YES]?0:1;
}}
