"use client";

import { motion } from "framer-motion";

/** The hero's one entrance on load. */
export function Enter({ children, className }: { children: React.ReactNode; className?: string }) {
  return (
    <motion.div
      className={className}
      initial={{ opacity: 0, y: 24 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ type: "spring", stiffness: 300, damping: 30, delay: 0.1 }}
    >
      {children}
    </motion.div>
  );
}
