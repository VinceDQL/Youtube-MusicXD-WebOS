#!/usr/bin/env python3
"""
Generate placeholder icons for YouTube Music XD webOS app
Creates icon.png (320x320) and largeIcon.png (1080x1080)
"""

from PIL import Image, ImageDraw, ImageFont
import os

def create_icon(size, output_path):
    """Create a YouTube Music XD style icon"""
    img = Image.new('RGBA', (size, size), (11, 11, 15, 255))  # #0b0b0f background
    draw = ImageDraw.Draw(img)

    # Draw YouTube play button (red rounded rect with white triangle)
    padding = size // 8
    button_size = size - 2 * padding
    button_rect = [padding, padding, size - padding, size - padding]

    # Red rounded rectangle background
    radius = size // 8
    draw.rounded_rectangle(button_rect, radius=radius, fill=(255, 0, 51, 255))  # #ff0033

    # White play triangle
    center_x = size // 2
    center_y = size // 2
    triangle_size = size // 4

    triangle = [
        (center_x - triangle_size // 2, center_y - triangle_size),
        (center_x - triangle_size // 2, center_y + triangle_size),
        (center_x + triangle_size, center_y),
    ]
    draw.polygon(triangle, fill=(255, 255, 255, 255))

    # Add "XD" text below the button
    try:
        font_size = size // 6
        # Try to use a system font
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", font_size)
    except:
        font = ImageFont.load_default()

    text = "XD"
    text_bbox = draw.textbbox((0, 0), text, font=font)
    text_width = text_bbox[2] - text_bbox[0]
    text_height = text_bbox[3] - text_bbox[1]

    text_x = (size - text_width) // 2
    text_y = size - padding - text_height - size // 20

    draw.text((text_x, text_y), text, font=font, fill=(255, 0, 51, 255))

    img.save(output_path)
    print(f"Created {output_path} ({size}x{size})")

def main():
    os.makedirs("../webos", exist_ok=True)

    # Generate icons
    create_icon(320, "../webos/icon.png")
    create_icon(1080, "../webos/largeIcon.png")

    # Also create a simple SVG version for reference
    svg_content = '''<?xml version="1.0" encoding="UTF-8"?>
<svg width="320" height="320" viewBox="0 0 320 320" xmlns="http://www.w3.org/2000/svg">
  <rect width="320" height="320" fill="#0b0b0f"/>
  <rect x="40" y="40" width="240" height="240" rx="40" fill="#ff0033"/>
  <polygon points="120,80 120,240 220,160" fill="white"/>
  <text x="160" y="290" font-family="Arial, sans-serif" font-size="50" font-weight="bold" fill="#ff0033" text-anchor="middle">XD</text>
</svg>'''

    with open("../webos/icon.svg", "w") as f:
        f.write(svg_content)

    print("Done!")

if __name__ == "__main__":
    main()