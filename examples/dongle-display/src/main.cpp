// Standalone LilyGO display probe. Arduino-ESP32 2.0.17, no display library.
#include <Arduino.h>
#include <SPI.h>
#ifdef GUI_DEMO
#include "../../dongle-io/src/pixel.h"
#endif

constexpr int rst=1, dc=2, mosi=3, cs=4, clk=5, bl=38, channel=3;
SPIClass lcd(FSPI);
void command(uint8_t op, const uint8_t *data=nullptr, size_t n=0) {
    digitalWrite(cs, LOW);
    digitalWrite(dc, LOW);
    lcd.transfer(op);
    digitalWrite(dc, HIGH);
    if (n) lcd.writeBytes(data, n);
    digitalWrite(cs, HIGH);
}

// A white border, four unique fiducials, a top arrow, colour bars and a grey ramp.
uint16_t pattern(int x, int y, int w, int h) {
    const uint16_t bars[] = {0xf800,0xffe0,0x07e0,0x07ff,0x001f,0xf81f,0xffff,0};
    if (!x || !y || x==w-1 || y==h-1) return 0xffff;
    if (x<9 || x>=w-9) {
        if (y<9) return x<9 ? 0xf800 : 0x07e0;
        if (y>=h-9) return x<9 ? 0xffe0 : 0x001f;
    }
    int dx=abs(x-w/2);
    if ((y>=3 && y<=10 && dx<=y-3) || (dx<=1 && y>=10 && y<16)) return 0xffff;
    if (x>=5 && x<w-5) {
        if (y>=h/4 && y<h*2/3) return bars[(x-5)*8/(w-10)];
        if (y>=h*2/3+3 && y<h-12) {
            int g=(x-5)*31/(w-11);
            return (g<<11) | ((g*63/31)<<5) | g;
        }
    }
    return 0x1084;
}

void draw(int q) {
    const uint8_t mad[] = {0xa8,0x08,0x68,0xcc};
    int w=q%2 ? 80 : 160, h=240-w;
    uint8_t x=q%2 ? 26 : 1, y=q%2 ? 1 : 26;
    uint8_t cols[]={0,x,0,uint8_t(x+w-1)}, rows[]={0,y,0,uint8_t(y+h-1)};
    command(0x36, mad+q, 1);
    command(0x2a, cols, 4);
    command(0x2b, rows, 4);
    command(0x2c);
    digitalWrite(cs, LOW);
    for (int j=0; j<h; ++j) {
        uint8_t line[320];
        for (int i=0; i<w; ++i) {
            uint16_t c=pattern(i,j,w,h);
            line[2*i]=c>>8;
            line[2*i+1]=c;
        }
        lcd.writeBytes(line, 2*w);
    }
    digitalWrite(cs, HIGH);
    Serial.printf("FRAME %d\n", q*90);
}

void setup() {
    Serial.begin(115200);
    for (int pin : {rst,dc,cs,bl}) pinMode(pin, OUTPUT);
    digitalWrite(bl,HIGH);
    digitalWrite(cs,HIGH);
    lcd.begin(clk,-1,mosi,-1);
    lcd.beginTransaction(SPISettings(20000000,MSBFIRST,SPI_MODE0));
    digitalWrite(rst,LOW); delay(20); digitalWrite(rst,HIGH); delay(120);
    command(0x11); delay(120);
    const uint8_t format=5;
    command(0x3a,&format,1);
    command(0x21);
    command(0x29);
    ledcSetup(channel,1000,8);
    ledcAttachPin(bl,channel);
    ledcWrite(channel,0);
#ifdef GUI_DEMO
    pinMode(clockPin, OUTPUT);
    digitalWrite(clockPin, LOW);
    pinMode(dataPin, OUTPUT);
    pinMode(bootPin, INPUT_PULLUP);
    Serial.println("T-Dongle-S3  /  ST7735 160 x 80");
    draw(0);
    pixel(54,207,117,31);
    Serial.println("Press BOOT to rotate the display");
#else
    for (int q=0; q<4; ++q) { draw(q); delay(1000); }
    ledcWrite(channel,128); Serial.println("HALF"); delay(1000);
    ledcWrite(channel,255); Serial.println("DARK"); delay(1000);
    ledcWrite(channel,0); Serial.println("RESTORED"); delay(1000);
    digitalWrite(rst,LOW); delay(20); digitalWrite(rst,HIGH);
    Serial.println("RESET");
#endif
}
void loop() {
#ifdef GUI_DEMO
    static int q=0;
    static bool pressed=false;
    bool down = digitalRead(bootPin) == LOW;
    if (down != pressed) {
        pressed = down;
        if (down) {
            pixel(255,152,32,31);
            q = (q+1)%4;
            draw(q);
        } else {
            pixel(54,207,117,31);
        }
    }
    delay(10);
#else
    delay(1000);
#endif
}
