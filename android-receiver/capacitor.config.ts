import type { CapacitorConfig } from '@capacitor/cli';

const config: CapacitorConfig = {
  appId: 'com.training.teaching.receiver',
  appName: '实训教学接收端',
  webDir: 'dist',
  android: {
    allowMixedContent: true,
    backgroundColor: '#000000',
  },
  server: {
    androidScheme: 'http',
  },
  plugins: {
    StatusBar: {
      style: 'DARK',
      backgroundColor: '#000000',
    },
  },
};

export default config;
