import { useEffect, useRef, useState } from "react";
import Image from "@tiptap/extension-image";
import Paragraph from "@tiptap/extension-paragraph";
import { NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from "@tiptap/react";
import { api } from "../api";
import { useMessages } from "../i18n";

const localImage = /^notes-images\/[0-9a-f]{64}\.png$/;
/**
 * Ảnh đã đọc (và đang đọc) theo tên file. Tên là mã băm nội dung nên không bao giờ cũ; giữ chừng này ảnh dùng gần nhất
 * để thẻ cuộn ra rồi vào lại không phải xin lại ảnh base64 qua kết nối nội bộ.
 */
const loadedImages = new Map<string, Promise<string>>();
const KEEP_IMAGES = 16;

function loadImage(reference: string): Promise<string> {
  let request = loadedImages.get(reference);
  if (request) {
    // Dùng lại: đưa xuống cuối hàng để không bị bỏ trước.
    loadedImages.delete(reference);
  } else {
    request = api.readNoteImage(reference);
    request.catch(() => {
      if (loadedImages.get(reference) === request) loadedImages.delete(reference);
    });
  }
  loadedImages.set(reference, request);
  while (loadedImages.size > KEEP_IMAGES) {
    const oldest = loadedImages.keys().next().value;
    if (oldest === undefined) break;
    loadedImages.delete(oldest);
  }
  return request;
}

export const NoteImageExtension = Image.extend({
  addNodeView() {
    return ReactNodeViewRenderer(NoteImageView);
  },
}).configure({ inline: true });

export const NoteParagraph = Paragraph.extend({
  parseMarkdown(token, helpers) {
    // Giữ ảnh đứng riêng trong paragraph vì ảnh ghi chú là node inline.
    if (token.tokens?.length === 1 && token.tokens[0].type === "image") {
      return helpers.createNode("paragraph", undefined, helpers.parseInline(token.tokens));
    }
    return this.parent?.(token, helpers) ?? [];
  },
});

function NoteImageView({ node }: NodeViewProps) {
  return (
    <NodeViewWrapper as="span" className="note-image-node" contentEditable={false}>
      <NoteImage reference={node.attrs.src} alt={node.attrs.alt} />
    </NodeViewWrapper>
  );
}

export function NoteImage({ reference, alt, lazy = false }: { reference?: string; alt?: string; lazy?: boolean }) {
  const m = useMessages();
  const element = useRef<HTMLSpanElement>(null);
  const [image, setImage] = useState<{ reference: string; src: string | null }>();
  useEffect(() => {
    if (!reference || !localImage.test(reference)) return;
    let active = true;
    const load = () => {
      loadImage(reference).then(
        (src) => {
          if (active) setImage({ reference, src });
        },
        () => {
          if (active) setImage({ reference, src: null });
        },
      );
    };
    let observer: IntersectionObserver | undefined;
    if (lazy && element.current) {
      observer = new IntersectionObserver((entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        observer?.disconnect();
        load();
      });
      observer.observe(element.current);
    } else {
      load();
    }
    return () => {
      active = false;
      observer?.disconnect();
    };
  }, [reference, lazy]);

  const current = image?.reference === reference ? image : undefined;
  return (
    <span ref={element} className="note-image">
      {current?.src ? <img src={current.src} alt={alt || m.notes.format.image} draggable={false} /> : (alt || m.notes.format.image)}
    </span>
  );
}

export async function storeClipboardImage(file: File) {
  const bitmap = await createImageBitmap(file);
  try {
    const maxBytes = 4 * 1024 * 1024;
    const canvas = document.createElement("canvas");
    const context = canvas.getContext("2d");
    if (!context) throw new Error("2D canvas unavailable");
    const encode = (maxSide: number) => {
      const scale = Math.min(1, maxSide / Math.max(bitmap.width, bitmap.height));
      canvas.width = Math.max(1, Math.round(bitmap.width * scale));
      canvas.height = Math.max(1, Math.round(bitmap.height * scale));
      context.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
      return new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
    };
    let png = await encode(1600);
    if (png && png.size > maxBytes) png = await encode(960);
    if (!png || png.size > maxBytes) throw new Error("Invalid PNG size");
    const payload = png;
    const data = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result).split(",", 2)[1]);
      reader.onerror = () => reject(reader.error);
      reader.readAsDataURL(payload);
    });
    return api.storeNoteImage(data);
  } finally {
    bitmap.close();
  }
}
