import { Provider } from '@/components/provider';
import type { ReactNode } from 'react';
import './global.css';

export const metadata = {
  title: {
    default: 'Docforge Benchmarks',
    template: '%s · Docforge Benchmarks',
  },
  description: 'Feature-equivalent documentation benchmark fixture built with Fumadocs.',
};

export default function Layout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" suppressHydrationWarning>
      <body className="flex flex-col min-h-screen antialiased">
        <Provider>{children}</Provider>
      </body>
    </html>
  );
}
