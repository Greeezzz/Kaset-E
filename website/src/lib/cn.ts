import { clsx, type ClassValue } from "clsx";
import { twMerge } from "tailwind-merge";

/** Gabung kelas Tailwind tanpa konflik urutan. */
export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
