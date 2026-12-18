# Ordered Renderer Features: Pilot qualification
1. Reproduce the false centroid with pixels from the project Coral range changing
   between captures while the Pilot moves to the left.
2. Identify the Pilot by its cockpit color and retain the Pilot-off difference.
   Log measured positions and frame numbers if the real Editor assertion fails.
3. Run the pixel regression and Editor suite. Check real WebGL drawing and PNG
   readback separately; only the paired Linux and Windows CI can close RO3c.
4. After the paired check, advance to RO3d reusable Renderer Assets and camera selection.
