import { renderToString } from "react-dom/server";
import { styled } from "@style-this/react";
import { css } from "@style-this/core";

export const render = (Component: any, props: any = {}) => renderToString(<Component {...props} />);

export const Base = styled.button`
  background: none;
  padding: 8px;
`;

export const Extended = styled(Base)`
  padding: 16px;
  color: red;
`;

export const override = css`
  background: blue;
`;

export const Box = styled.div<{ size: number; color: string }>`
  width: ${({ size }) => size}px;
  color: ${({ color }) => color};
  opacity: ${({ props }) => (props.title ? 0.5 : 1)};
`;

export const OuterBox = styled(Box)<{ gap: number }>`
  gap: ${({ gap }) => gap}px;
`;

const Probe = (props: any) => (
  <span
    className={props.className}
    style={props.style}
    data-tone={props.styleProps?.tone}
    data-ref={props.ref?.current}
  />
);

export const StyledProbe = styled(Probe)<{ tone: string }>`
  color: ${({ tone }) => tone};
`;
