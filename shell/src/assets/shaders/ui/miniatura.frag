#version 440

// Una ventana en chico: promedia los píxeles que caen en cada punto (con uno solo el texto salía picado) y redondea
// las esquinas. Sin mipmaps: cuestan un tercio más de memoria y en alguna gráfica salían a medio hacer.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;

layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 itemSize;
    vec2 fuente;
    float radio;
};

layout(binding = 1) uniform sampler2D src;

void main() {
    vec2 paso = 1.0 / itemSize;
    // Cada muestra ya promedia 2x2: con 6x6 alcanza para una ventana 12 veces más chica.
    vec2 n = clamp(ceil(fuente / itemSize * 0.5), 1.0, 6.0);
    vec4 suma = vec4(0.0);
    for (int i = 0; i < 6; i++) {
        for (int j = 0; j < 6; j++) {
            if (float(i) < n.x && float(j) < n.y)
                suma += texture(src, qt_TexCoord0 + ((vec2(float(i), float(j)) + 0.5) / n - 0.5) * paso);
        }
    }
    vec2 h = itemSize * 0.5;
    float r = min(radio, min(h.x, h.y));
    vec2 q = abs(qt_TexCoord0 * itemSize - h) - h + r;
    float d = min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
    fragColor = suma / (n.x * n.y) * (clamp(0.5 - d, 0.0, 1.0) * qt_Opacity);
}
