// Independent Arduino-ESP32 probe. No display, FastLED or network dependencies.
#include "pixel.h"

void setup() {
    Serial.begin(115200);
    pinMode(bootPin, INPUT_PULLUP);
    pinMode(clockPin, OUTPUT);
    digitalWrite(clockPin, LOW);
    pinMode(dataPin, OUTPUT);
    Serial.println("IO READY");
}

void loop() {
    static bool down = false, longSent = false;
    static uint32_t started = 0, last = 0;
    static unsigned step = 0;
    const uint32_t now = millis();
    bool pressed = digitalRead(bootPin) == LOW;
    if (pressed != down) {
        down = pressed;
        if (pressed) {
            started = now;
            longSent = false;
            Serial.println("BUTTON PRESS");
        } else {
            Serial.printf("BUTTON RELEASE %lu\n", (unsigned long)(now-started));
        }
    }
    if (down && !longSent && now-started >= 1000) {
        longSent = true;
        Serial.println("BUTTON LONG");
    }
    if (now-last >= 250) {
        last = now;
        switch (step++ % 5) {
            case 0: pixel(255,0,0,31); break;
            case 1: pixel(0,255,0,31); break;
            case 2: pixel(0,0,255,31); break;
            case 3: pixel(31,62,93,10); break;
            case 4: pixel(255,255,255,0); break;
        }
    }
    delay(2);
}
