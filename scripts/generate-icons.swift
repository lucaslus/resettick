#!/usr/bin/env swift
// Generates a clean 1024x1024 macOS/Android app icon PNG for ResetTick using CoreGraphics.
import AppKit
import Foundation

let root = URL(fileURLWithPath: CommandLine.arguments.count > 1 ? CommandLine.arguments[1] : ".")
let outAssets = root.appendingPathComponent("assets/icon.png")
let outAndroid = root.appendingPathComponent("android/app/src/main/res/mipmap-xxxhdpi/ic_launcher.png")

func renderIcon(size: Int, rounded: Bool, insetRatio: CGFloat) -> Data? {
    guard let rep = NSBitmapImageRep(
        bitmapDataPlanes: nil,
        pixelsWide: size,
        pixelsHigh: size,
        bitsPerSample: 8,
        samplesPerPixel: 4,
        hasAlpha: true,
        isPlanar: false,
        colorSpaceName: .deviceRGB,
        bytesPerRow: 0,
        bitsPerPixel: 0
    ) else { return nil }

    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    let ctx = NSGraphicsContext.current!.cgContext
    let s = CGFloat(size)

    ctx.clear(CGRect(x: 0, y: 0, width: s, height: s))

    let inset = s * insetRatio
    let box = CGRect(x: inset, y: inset, width: s - 2 * inset, height: s - 2 * inset)
    let corner = rounded ? box.width * 0.225 : 0

    let bgPath = CGPath(roundedRect: box, cornerWidth: corner, cornerHeight: corner, transform: nil)
    ctx.saveGState()
    ctx.addPath(bgPath)
    ctx.clip()

    // Diagonal indigo-to-violet gradient matching the app accent (#5B6CFF -> #3B49DF).
    let colors = [
        NSColor(calibratedRed: 0.42, green: 0.49, blue: 1.00, alpha: 1.0).cgColor,
        NSColor(calibratedRed: 0.27, green: 0.33, blue: 0.89, alpha: 1.0).cgColor,
        NSColor(calibratedRed: 0.16, green: 0.19, blue: 0.56, alpha: 1.0).cgColor,
    ] as CFArray
    let locs: [CGFloat] = [0.0, 0.52, 1.0]
    let space = CGColorSpaceCreateDeviceRGB()
    if let grad = CGGradient(colorsSpace: space, colors: colors, locations: locs) {
        ctx.drawLinearGradient(
            grad,
            start: CGPoint(x: box.minX, y: box.maxY),
            end: CGPoint(x: box.maxX, y: box.minY),
            options: []
        )
    }

    // Subtle soft radial highlight top-left.
    let glowColors = [
        NSColor(calibratedWhite: 1.0, alpha: 0.22).cgColor,
        NSColor(calibratedWhite: 1.0, alpha: 0.0).cgColor,
    ] as CFArray
    if let glow = CGGradient(colorsSpace: space, colors: glowColors, locations: [0.0, 1.0]) {
        let center = CGPoint(x: box.minX + box.width * 0.32, y: box.minY + box.height * 0.72)
        ctx.drawRadialGradient(
            glow,
            startCenter: center,
            startRadius: 0,
            endCenter: center,
            endRadius: box.width * 0.58,
            options: []
        )
    }
    ctx.restoreGState()

    // Draw crisp timer ring + reset arrow + clock hands.
    let cx = s * 0.5
    let cy = s * 0.5
    let r = box.width * 0.295
    let lw = box.width * 0.068

    // Faint full track ring.
    ctx.setStrokeColor(NSColor(calibratedWhite: 1.0, alpha: 0.24).cgColor)
    ctx.setLineWidth(lw)
    ctx.setLineCap(.round)
    ctx.addEllipse(in: CGRect(x: cx - r, y: cy - r, width: 2 * r, height: 2 * r))
    ctx.strokePath()

    // Bright arc (progress ring) from 12 o'clock clockwise ~275 deg.
    ctx.setStrokeColor(NSColor.white.cgColor)
    ctx.setLineWidth(lw)
    ctx.setLineCap(.round)
    ctx.addArc(
        center: CGPoint(x: cx, y: cy),
        radius: r,
        startAngle: CGFloat.pi * 0.5,
        endAngle: CGFloat.pi * 0.5 + CGFloat.pi * 1.48,
        clockwise: false
    )
    ctx.strokePath()

    // Emerald dot at the leading edge representing "reset ready".
    let dotAngle = CGFloat.pi * 0.5
    let dx = cx + cos(dotAngle) * r
    let dy = cy + sin(dotAngle) * r
    let dotR = lw * 0.78
    ctx.setFillColor(NSColor(calibratedRed: 0.20, green: 0.83, blue: 0.60, alpha: 1.0).cgColor)
    ctx.fillEllipse(in: CGRect(x: dx - dotR, y: dy - dotR, width: 2 * dotR, height: 2 * dotR))

    // Clock hands.
    ctx.setStrokeColor(NSColor.white.cgColor)
    ctx.setLineWidth(lw * 0.88)
    ctx.setLineCap(.round)
    ctx.move(to: CGPoint(x: cx, y: cy))
    ctx.addLine(to: CGPoint(x: cx, y: cy + r * 0.50))
    ctx.strokePath()

    ctx.move(to: CGPoint(x: cx, y: cy))
    ctx.addLine(to: CGPoint(x: cx + r * 0.36, y: cy - r * 0.20))
    ctx.strokePath()

    // Center cap.
    let capR = lw * 0.6
    ctx.setFillColor(NSColor.white.cgColor)
    ctx.fillEllipse(in: CGRect(x: cx - capR, y: cy - capR, width: 2 * capR, height: 2 * capR))

    NSGraphicsContext.restoreGraphicsState()
    return rep.representation(using: .png, properties: [:])
}

let fm = FileManager.default
try fm.createDirectory(at: outAssets.deletingLastPathComponent(), withIntermediateDirectories: true)
try fm.createDirectory(at: outAndroid.deletingLastPathComponent(), withIntermediateDirectories: true)

if let macPng = renderIcon(size: 1024, rounded: true, insetRatio: 0.095) {
    try macPng.write(to: outAssets)
    print("Wrote \(outAssets.path) (\(macPng.count) bytes)")
}
if let androidPng = renderIcon(size: 192, rounded: true, insetRatio: 0.04) {
    try androidPng.write(to: outAndroid)
    print("Wrote \(outAndroid.path) (\(androidPng.count) bytes)")
}
