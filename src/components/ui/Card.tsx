'use client';

import * as React from 'react';
import { cn } from '@/lib/utils';

type CardProps = Omit<
  React.HTMLAttributes<HTMLDivElement>,
  'onAnimationStart' | 'onDragStart' | 'onDragEnd' | 'onDrag'
>;

export const Card = React.forwardRef<HTMLDivElement, CardProps>(
  ({ className, ...props }, ref) => (
    <div
      ref={ref}
      className={cn('glass rounded-2xl p-4', className)}
      {...props}
    />
  )
);
Card.displayName = 'Card';
