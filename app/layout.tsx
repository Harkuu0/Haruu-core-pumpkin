import type {Metadata} from 'next';
import './globals.css'; // Global styles

export const metadata: Metadata = {
  title: 'Haruu-Core — HaruuMC Plugin Suite',
  description: 'HaruuMC Eco-Sword & Mace SMP core plugin workspace and configuration guide (haruumc.vn).',
  openGraph: {
    title: 'Haruu-Core — HaruuMC Plugin Suite',
    description: 'HaruuMC Eco-Sword & Mace SMP core plugin workspace and configuration guide (haruumc.vn).',
    type: 'website',
  },
  twitter: {
    card: 'summary_large_image',
    title: 'Haruu-Core — HaruuMC Plugin Suite',
    description: 'HaruuMC Eco-Sword & Mace SMP core plugin workspace and configuration guide (haruumc.vn).',
  },
};

export default function RootLayout({children}: {children: React.ReactNode}) {
  return (
    <html lang="en">
      <body suppressHydrationWarning>{children}</body>
    </html>
  );
}
