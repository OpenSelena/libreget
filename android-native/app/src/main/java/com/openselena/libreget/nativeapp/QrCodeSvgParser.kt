package com.openselena.libreget.nativeapp

data class SvgRect(
    val x: Float,
    val y: Float,
    val width: Float,
    val height: Float,
)

data class ParsedQrSvg(
    val width: Float,
    val height: Float,
    val darkRects: List<SvgRect>,
)

/**
 * Lightweight parser for SVG output produced by the Rust `qrcode` crate.
 */
object QrCodeSvgParser {
    private val VIEWBOX_RE = Regex("""viewBox=["'][\d.]+\s+[\d.]+\s+([\d.]+)\s+([\d.]+)["']""")
    private val DARK_PATH_RE = Regex("""<path[^>]*\sd=["']([^"']+)["']""")
    private val RECT_RE = Regex("""<rect[^>]*\sx=["']([\d.]+)["'][^>]*\sy=["']([\d.]+)["'][^>]*\swidth=["']([\d.]+)["'][^>]*\sheight=["']([\d.]+)["'][^>]*fill=["'](#000|#000000|black)["']""", RegexOption.IGNORE_CASE)
    private val TOKEN_RE = Regex("""[MmHhVvLlZz]|-?\d+(?:\.\d+)?""")

    fun parse(svg: String): ParsedQrSvg? {
        if (svg.isBlank()) return null
        val vbMatch = VIEWBOX_RE.find(svg) ?: return null
        val width = vbMatch.groupValues[1].toFloatOrNull() ?: return null
        val height = vbMatch.groupValues[2].toFloatOrNull() ?: return null
        if (width <= 0f || height <= 0f) return null

        val rects = ArrayList<SvgRect>()
        for (rectMatch in RECT_RE.findAll(svg)) {
            val rx = rectMatch.groupValues[1].toFloatOrNull() ?: continue
            val ry = rectMatch.groupValues[2].toFloatOrNull() ?: continue
            val rw = rectMatch.groupValues[3].toFloatOrNull() ?: continue
            val rh = rectMatch.groupValues[4].toFloatOrNull() ?: continue
            if (rw > 0f && rh > 0f) {
                rects.add(SvgRect(rx, ry, rw, rh))
            }
        }

        val pathMatch = DARK_PATH_RE.find(svg)
        if (pathMatch != null) {
            rects.addAll(parsePathData(pathMatch.groupValues[1]))
        }
        if (rects.isEmpty()) return null
        return ParsedQrSvg(width = width, height = height, darkRects = rects)
    }

    private fun parsePathData(d: String): List<SvgRect> {
        val tokens = TOKEN_RE.findAll(d).map { it.value }.toList()
        val rects = ArrayList<SvgRect>()
        var idx = 0
        var curX = 0f
        var curY = 0f
        var minX = Float.MAX_VALUE
        var minY = Float.MAX_VALUE
        var maxX = Float.MIN_VALUE
        var maxY = Float.MIN_VALUE
        var hasSubpath = false

        fun recordPoint(x: Float, y: Float) {
            minX = minOf(minX, x)
            minY = minOf(minY, y)
            maxX = maxOf(maxX, x)
            maxY = maxOf(maxY, y)
        }

        fun flushSubpath() {
            if (hasSubpath && maxX > minX && maxY > minY) {
                rects.add(SvgRect(minX, minY, maxX - minX, maxY - minY))
            }
            hasSubpath = false
            minX = Float.MAX_VALUE
            minY = Float.MAX_VALUE
            maxX = Float.MIN_VALUE
            maxY = Float.MIN_VALUE
        }

        while (idx < tokens.size) {
            when (val cmd = tokens[idx++]) {
                "M", "m" -> {
                    flushSubpath()
                    val x = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    val y = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curX = if (cmd == "m") curX + x else x
                    curY = if (cmd == "m") curY + y else y
                    hasSubpath = true
                    recordPoint(curX, curY)
                }
                "h" -> {
                    val dx = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curX += dx
                    recordPoint(curX, curY)
                }
                "H" -> {
                    val nx = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curX = nx
                    recordPoint(curX, curY)
                }
                "v" -> {
                    val dy = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curY += dy
                    recordPoint(curX, curY)
                }
                "V" -> {
                    val ny = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curY = ny
                    recordPoint(curX, curY)
                }
                "L", "l" -> {
                    val lx = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    val ly = tokens.getOrNull(idx++)?.toFloatOrNull() ?: break
                    curX = if (cmd == "l") curX + lx else lx
                    curY = if (cmd == "l") curY + ly else ly
                    recordPoint(curX, curY)
                }
                "Z", "z" -> flushSubpath()
            }
        }
        flushSubpath()
        return rects
    }
}
