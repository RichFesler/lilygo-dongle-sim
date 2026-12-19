#pragma once
#include <Arduino.h>

constexpr int clockPin = 39, dataPin = 40, bootPin = 0;
void sendByte(uint8_t value) {
    for (int bit = 7; bit >= 0; --bit) {
        digitalWrite(dataPin, (value >> bit) & 1);
        digitalWrite(clockPin, HIGH);
        digitalWrite(clockPin, LOW);
    }
}

void pixel(uint8_t r, uint8_t g, uint8_t b, uint8_t brightness) {
    for (int i=0; i<4; ++i) sendByte(0);
    sendByte(0xe0 | (brightness & 31));
    sendByte(b);
    sendByte(g);
    sendByte(r);
    for (int i=0; i<4; ++i) sendByte(0xff);
    Serial.printf("PIXEL %u %u %u %u\n", r, g, b, brightness);
}
