# PowerPoint (PPTX) support

PPTX support was removed. Aircue plays local videos, images, and PDF documents.

Earlier versions converted PPTX to PDF with LibreOffice and then rasterized the pages.
That path was static only, depended on LibreOffice, and was never compared against
Microsoft PowerPoint, so it is no longer offered.

To use a PowerPoint deck, export it to PDF (File > Export > PDF, or Save As > PDF)
and add the PDF to the playlist.

Playlist rows saved by earlier versions that point at a .pptx file are kept.
They are shown as "PPTX (unsupported) · Unsupported, export to PDF" and are not deleted.
