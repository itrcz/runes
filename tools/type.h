// Шрифт растеризуется при сборке. Для игры не нужен системный шрифт.
static NSColor *rgb(unsigned c) {
    return [NSColor colorWithSRGBRed:(c>>16)/255. green:((c>>8)&255)/255. blue:(c&255)/255. alpha:1];
}
static void letters(NSString *text,NSRect rect,NSString *fontName,unsigned face,unsigned edge,int depth) {
    NSFont *font=[NSFont fontWithName:fontName size:100]?:[NSFont boldSystemFontOfSize:100];
    NSDictionary *attr=@{NSFontAttributeName:font};
    NSSize size=[text sizeWithAttributes:attr];
    [NSGraphicsContext saveGraphicsState];
    NSAffineTransform *a=[NSAffineTransform transform];
    [a translateXBy:rect.origin.x yBy:rect.origin.y];
    [a scaleXBy:rect.size.width/size.width yBy:rect.size.height/(font.capHeight+1)];
    [a concat];
    NSPoint origin=NSMakePoint(0,font.descender-1);
    for(int i=depth;i>=0;i--){
        NSPoint pos=NSMakePoint(0,origin.y-i);
        [text drawAtPoint:pos withAttributes:@{NSFontAttributeName:font,
            NSStrokeWidthAttributeName:@(-6),NSStrokeColorAttributeName:rgb(0x102643),
            NSForegroundColorAttributeName:rgb(0x102643)}];
    }
    for(int i=depth;i>=0;i--){
        [text drawAtPoint:NSMakePoint(0,origin.y-i) withAttributes:@{NSFontAttributeName:font,
            NSForegroundColorAttributeName:rgb(i?edge:face)}];
    }
    [NSGraphicsContext restoreGraphicsState];
}
static NSBitmapImageRep *art(int w,int h,void(^draw)(void)){
    NSBitmapImageRep *b=[[NSBitmapImageRep alloc]initWithBitmapDataPlanes:NULL pixelsWide:w pixelsHigh:h bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:w*4 bitsPerPixel:32];
    [NSGraphicsContext saveGraphicsState];
    [NSGraphicsContext setCurrentContext:[NSGraphicsContext graphicsContextWithBitmapImageRep:b]];
    draw();
    [NSGraphicsContext restoreGraphicsState];
    return b;
}
static void fonts(uint32_t *out) {
    NSString *chars=@"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ−×©!?.";
    NSBitmapImageRep *glyphs=art(512,192,^{
        for(int i=0;i<chars.length;i++) {
            NSString *s=[chars substringWithRange:NSMakeRange(i,1)];
            for(int row=0;row<2;row++)
                letters(s,NSMakeRect(i%16*32+(i==18?10:3),160-(i/16+3*row)*32+6,i==18?12:26,23),
                    @"AvenirNext-Heavy",row?0xffdd63:0xffffff,row?0xc45e10:0x4297c4,7);
        }
    });
    render(glyphs.CGImage,out,512,192);
    render(bitmap(@"source/title.png").CGImage,out+512*192,704,352);
    [[glyphs representationUsingType:NSBitmapImageFileTypePNG properties:@{}]writeToFile:@"source/font.png" atomically:YES];
}
