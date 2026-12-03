import { forwardRef, type ButtonHTMLAttributes } from "react";
import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import { cn } from "../../lib/cn";

// shadcn/ui's Radix + CVA composition, adapted to Arthai's theme and API.
export const buttonVariants = cva(
  "inline-flex items-center justify-center gap-2 rounded-xl font-medium transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-accent/60 disabled:pointer-events-none disabled:opacity-45",
  { variants: {
    variant: {
      primary: "bg-ink text-canvas hover:opacity-90",
      ghost: "text-muted hover:bg-ink/5 hover:text-ink",
      outline: "border border-line bg-panel/70 text-ink hover:border-muted/50",
    },
    size: { sm: "h-8 px-3 text-xs", md: "h-11 px-4 text-sm", icon: "h-9 w-9" },
  }, defaultVariants: { variant: "primary", size: "md" } },
);
type Props = ButtonHTMLAttributes<HTMLButtonElement> & VariantProps<typeof buttonVariants> & { asChild?: boolean };
export const Button = forwardRef<HTMLButtonElement, Props>(({ className, variant, size, asChild = false, ...props }, ref) => {
  const Component = asChild ? Slot : "button";
  return <Component ref={ref} className={cn(buttonVariants({ variant, size, className }))} {...props}/>;
});
Button.displayName = "Button";
