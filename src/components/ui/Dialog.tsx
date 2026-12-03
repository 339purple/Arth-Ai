import * as DialogPrimitive from "@radix-ui/react-dialog";
import { forwardRef, type ComponentPropsWithoutRef, type ElementRef } from "react";
import { cn } from "../../lib/cn";

// shadcn/ui Radix composition: focus trapping, Escape dismissal and restoration.
export const Dialog = DialogPrimitive.Root;
export const DialogTitle = DialogPrimitive.Title;
export const DialogDescription = DialogPrimitive.Description;
export const DialogContent = forwardRef<ElementRef<typeof DialogPrimitive.Content>, ComponentPropsWithoutRef<typeof DialogPrimitive.Content>>(({ className, children, ...props }, ref) => (
  <DialogPrimitive.Portal>
    <DialogPrimitive.Overlay className="fixed inset-0 z-50 bg-black/45 backdrop-blur-sm"/>
    <DialogPrimitive.Content ref={ref} className={cn("fixed left-1/2 top-1/2 z-50 flex h-[min(760px,92vh)] w-[min(1040px,96vw)] -translate-x-1/2 -translate-y-1/2 overflow-hidden rounded-3xl border border-line bg-canvas shadow-2xl focus:outline-none", className)} {...props}>{children}</DialogPrimitive.Content>
  </DialogPrimitive.Portal>
));
DialogContent.displayName = "DialogContent";
