#version 440
// One column of the spectrogram: 32 bins, the lowest at the bottom, the stronger the denser.

layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    mat4 lows;
    mat4 highs;
    vec4 ink;
};

void main() {
    int bin = int(clamp((1.0 - qt_TexCoord0.y) * 32.0, 0.0, 31.0));
    int at = bin < 16 ? bin : bin - 16;
    // QML fills a matrix row by row, GLSL reads it column by column.
    int column = at - 4 * (at / 4);
    float value = bin < 16 ? lows[column][at / 4] : highs[column][at / 4];
    // Squared: the loud stands out from the steady rest.
    fragColor = ink * value * value * qt_Opacity;
}
